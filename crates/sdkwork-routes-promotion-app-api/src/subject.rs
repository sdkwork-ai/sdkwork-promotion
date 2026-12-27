use axum::Extension;
use sdkwork_iam_context_service::{IamAppContext, LoginScope};
use sdkwork_web_core::{WebLoginScope, WebRequestContext};

#[derive(Debug, Clone)]
pub(crate) struct AppRuntimeSubject {
    pub tenant_id: String,
    /// Canonical, non-optional organization scope resolved once at the
    /// boundary: `"0"` for a `TENANT` login and the positive organization id
    /// for an `ORGANIZATION` login.
    pub organization_id: String,
    pub user_id: String,
}

impl AppRuntimeSubject {
    /// Catalogue subject for an anonymous storefront visitor: the configured
    /// public tenant's tenant-global (`organization_id = '0'`) catalogue plane,
    /// with no user.
    fn public_catalog(tenant_id: String) -> Self {
        Self {
            tenant_id,
            organization_id: sdkwork_iam_context_service::PLATFORM_ORGANIZATION_ID.to_owned(),
            user_id: String::new(),
        }
    }
}

pub(crate) fn app_runtime_subject_from_extension(
    context: Option<Extension<IamAppContext>>,
) -> Result<AppRuntimeSubject, String> {
    let Some(Extension(context)) = context else {
        return Err("authenticated runtime context is required".to_owned());
    };
    app_runtime_subject_from_iam(&context)
}

pub(crate) fn app_runtime_subject_from_iam(
    context: &IamAppContext,
) -> Result<AppRuntimeSubject, String> {
    let tenant_id = required_context_text(&context.tenant_id, "tenant_id")?;
    let user_id = required_context_text(&context.user_id, "user_id")?;
    let organization_id = resolve_iam_organization_scope(context)?;

    Ok(AppRuntimeSubject {
        tenant_id,
        organization_id,
        user_id,
    })
}

/// Resolves the verified login scope into its single canonical runtime
/// representation. A tenant login binds the tenant-global sentinel `"0"`; an
/// organization login must carry a usable positive organization id and fails
/// closed when it is missing, blank, zero, or otherwise unusable.
fn resolve_iam_organization_scope(context: &IamAppContext) -> Result<String, String> {
    let raw = context
        .organization_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    match context.login_scope {
        LoginScope::Tenant => {
            if let Some(value) = raw {
                if value != sdkwork_iam_context_service::PLATFORM_ORGANIZATION_ID {
                    return Err(
                        "tenant login context must not carry a positive organization scope"
                            .to_owned(),
                    );
                }
            }
            Ok(sdkwork_iam_context_service::PLATFORM_ORGANIZATION_ID.to_owned())
        }
        LoginScope::Organization => {
            canonical_organization_scope(raw).ok_or_else(|| {
                "organization login requires a usable resolved organization scope".to_owned()
            })
        }
    }
}

fn canonical_organization_scope(value: Option<&str>) -> Option<String> {
    let value = value?.trim();
    if value.is_empty() {
        return None;
    }
    let mapped = sdkwork_utils_rust::organization_scope_id(Some(value))?;
    if mapped == 0 {
        return None;
    }
    Some(mapped.to_string())
}

/// Tenant id owning the public storefront catalogue, used when an
/// optional-credential route is called without a signed-in principal.
///
/// It comes only from explicit configuration (`PROMOTION_PUBLIC_TENANT_ID`); a
/// missing or blank value fails closed instead of guessing a platform tenant.
pub(crate) fn public_tenant_id() -> Result<String, String> {
    let value = std::env::var("PROMOTION_PUBLIC_TENANT_ID").map_err(|_| {
        "PROMOTION_PUBLIC_TENANT_ID must configure the public catalogue tenant".to_owned()
    })?;
    let value = value.trim();
    if value.is_empty() {
        return Err("PROMOTION_PUBLIC_TENANT_ID must not be blank".to_owned());
    }
    Ok(value.to_owned())
}

/// Resolve the subject for optional-credential (`dual-token-or-anonymous`)
/// catalogue reads: the signed-in principal when credentials were presented,
/// otherwise the configured public tenant's tenant-global plane.
pub(crate) fn catalog_runtime_subject(
    context: Option<&WebRequestContext>,
) -> Result<AppRuntimeSubject, String> {
    let Some(principal) = context.and_then(|context| context.principal()) else {
        return Ok(AppRuntimeSubject::public_catalog(public_tenant_id()?));
    };

    let tenant_id = required_context_text(principal.tenant_id(), "tenant_id")?;
    let organization_id = match principal.login_scope() {
        WebLoginScope::Tenant => {
            let scope = principal.organization_scope();
            if scope != sdkwork_iam_context_service::PLATFORM_ORGANIZATION_ID {
                return Err(
                    "tenant principal must not carry a positive organization scope".to_owned(),
                );
            }
            sdkwork_iam_context_service::PLATFORM_ORGANIZATION_ID.to_owned()
        }
        WebLoginScope::Organization => canonical_organization_scope(principal.organization_id())
            .ok_or_else(|| {
                "organization principal requires a usable resolved organization scope".to_owned()
            })?,
    };

    Ok(AppRuntimeSubject {
        tenant_id,
        organization_id,
        user_id: required_context_text(principal.user_id(), "user_id")?,
    })
}

fn required_context_text(value: &str, field_name: &'static str) -> Result<String, String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(format!(
            "authenticated runtime context {field_name} is required"
        ));
    }
    Ok(value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdkwork_iam_context_service::{
        AuthLevel, DeploymentMode, Environment, IamAppContext, IamUserSurface, LoginScope,
    };

    fn context(organization_id: Option<&str>) -> IamAppContext {
        let mut context = IamAppContext::new(
            "100001",
            organization_id,
            "1",
            "session-1",
            "sdkwork-promotion",
            Environment::Dev,
            DeploymentMode::Saas,
            AuthLevel::Password,
            vec!["tenant:100001".to_owned()],
            vec!["promotions.offers.read".to_owned()],
        );
        context.user_surface = IamUserSurface {
            app: true,
            organization_member: true,
        };
        context
    }

    #[test]
    fn tenant_login_resolves_to_exact_tenant_global_scope() {
        let subject = app_runtime_subject_from_iam(&context(None)).expect("tenant subject");
        assert_eq!(subject.organization_id, "0");
        assert_eq!(context(None).login_scope, LoginScope::Tenant);
    }

    #[test]
    fn organization_login_resolves_to_positive_organization_scope() {
        let subject = app_runtime_subject_from_iam(&context(Some("100002")))
            .expect("organization subject");
        assert_eq!(subject.organization_id, "100002");
    }

    #[test]
    fn enterprise_organization_id_maps_to_its_canonical_positive_scope() {
        let raw = "iamorg-25d391c8-2a37-41f4-8b66-5d03f235147e";
        let subject =
            app_runtime_subject_from_iam(&context(Some(raw))).expect("enterprise organization");
        assert_ne!(subject.organization_id, "0");
        assert_eq!(
            subject.organization_id,
            sdkwork_utils_rust::organization_scope_id(Some(raw))
                .expect("mapped scope")
                .to_string()
        );
    }

    #[test]
    fn organization_login_with_missing_or_blank_scope_fails_closed() {
        let mut missing = context(Some("100002"));
        missing.login_scope = LoginScope::Organization;
        missing.organization_id = None;
        let error = app_runtime_subject_from_iam(&missing)
            .expect_err("missing organization scope must fail");
        assert!(error.contains("organization scope"));

        let mut blank = context(Some("100002"));
        blank.login_scope = LoginScope::Organization;
        blank.organization_id = Some("   ".to_owned());
        let error = app_runtime_subject_from_iam(&blank)
            .expect_err("blank organization scope must fail");
        assert!(error.contains("organization scope"));

        let mut zero = context(Some("100002"));
        zero.login_scope = LoginScope::Organization;
        zero.organization_id = Some("0".to_owned());
        assert!(app_runtime_subject_from_iam(&zero).is_err());
    }

    #[test]
    fn tenant_login_with_contradictory_organization_scope_fails_closed() {
        let mut contradictory = context(None);
        contradictory.login_scope = LoginScope::Tenant;
        contradictory.organization_id = Some("100002".to_owned());
        assert!(app_runtime_subject_from_iam(&contradictory).is_err());
    }
}
