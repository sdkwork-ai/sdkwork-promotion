use sdkwork_commerce_promotion_service::PromotionAdminScope;
use sdkwork_iam_context_service::{IamAppContext, LoginScope};

pub(crate) fn backend_operator_scope_from_iam(
    context: &IamAppContext,
) -> Result<PromotionAdminScope, String> {
    let tenant_id = context
        .tenant_id
        .trim()
        .parse::<i64>()
        .map_err(|_| "authenticated runtime context tenant_id must be numeric".to_owned())?;
    if tenant_id <= 0 {
        return Err("authenticated runtime context tenant_id must be positive".to_owned());
    }
    let organization_id = resolve_organization_scope(context)?;
    PromotionAdminScope::new(tenant_id, organization_id, context.user_id.clone())
        .map_err(|error| error.message().to_owned())
}

/// Resolves the verified login scope to the single canonical numeric
/// organization scope: `0` for a `TENANT` login and a positive id for an
/// `ORGANIZATION` login. Missing, blank, zero, or unusable organization scope
/// on an organization login fails closed; it is never defaulted to `0`.
fn resolve_organization_scope(context: &IamAppContext) -> Result<i64, String> {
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
            Ok(0)
        }
        LoginScope::Organization => {
            let value = raw.ok_or_else(|| {
                "authenticated organization login requires a resolved organization scope"
                    .to_owned()
            })?;
            let mapped = sdkwork_utils_rust::organization_scope_id(Some(value)).ok_or_else(|| {
                "authenticated organization login requires a usable organization scope".to_owned()
            })?;
            if mapped == 0 {
                return Err(
                    "authenticated organization login requires a positive organization scope"
                        .to_owned(),
                );
            }
            i64::try_from(mapped)
                .map_err(|_| "authenticated runtime context organization_id is out of range".to_owned())
        }
    }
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
            vec!["commerce.marketing.read".to_owned()],
        );
        context.user_surface = IamUserSurface {
            app: true,
            organization_member: true,
        };
        context
    }

    #[test]
    fn tenant_login_resolves_to_zero_scope() {
        let scope = backend_operator_scope_from_iam(&context(None)).expect("tenant scope");
        assert_eq!(scope.organization_id, 0);
    }

    #[test]
    fn organization_login_resolves_to_positive_scope() {
        let scope =
            backend_operator_scope_from_iam(&context(Some("300001"))).expect("organization scope");
        assert_eq!(scope.organization_id, 300001);
    }

    #[test]
    fn missing_blank_or_zero_organization_scope_for_organization_login_fails_closed() {
        for organization_id in [None, Some("   "), Some("0")] {
            let mut context = context(Some("300001"));
            context.login_scope = LoginScope::Organization;
            context.organization_id = organization_id.map(str::to_owned);
            let error = backend_operator_scope_from_iam(&context)
                .expect_err("missing organization scope must fail closed");
            assert!(error.contains("organization"), "unexpected error: {error}");
        }
    }

    #[test]
    fn tenant_login_with_contradictory_organization_scope_fails_closed() {
        let mut context = context(None);
        context.login_scope = LoginScope::Tenant;
        context.organization_id = Some("300001".to_owned());
        assert!(backend_operator_scope_from_iam(&context).is_err());
    }
}
