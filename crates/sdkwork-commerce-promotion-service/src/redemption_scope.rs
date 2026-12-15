//! Redemption scope for coupon offers.
//!
//! Offer ownership (`promotion_offer.organization_id`) is an administrative
//! ownership fact. This module models the independent question of who may use
//! the coupon. A coupon created by an organization is globally usable by
//! default, including by the platform organization `0`; an operator may narrow
//! it to named organizations, the owner organization, and/or named cities.

use sdkwork_contract_service::CommerceServiceError;

pub const REDEMPTION_SCOPE_GLOBAL: &str = "GLOBAL";
pub const REDEMPTION_SCOPE_SPECIFIED_ORGANIZATIONS: &str = "SPECIFIED_ORGANIZATIONS";
pub const REDEMPTION_SCOPE_CURRENT_ORGANIZATION: &str = "CURRENT_ORGANIZATION";
pub const REDEMPTION_SCOPE_MAX_ORGANIZATIONS: usize = 200;
pub const REDEMPTION_SCOPE_MAX_CITIES: usize = 500;
pub const REDEMPTION_SCOPE_MAX_TOKEN_CHARS: usize = 64;

/// Default redemption scope for a newly created coupon when the creator did not
/// choose one.
///
/// Tenant-level operators (`organization_id = 0`, including the system super
/// administrator) create globally usable coupons by default. An organization
/// user creates a coupon intended for their own organization unless they
/// explicitly widen (or further narrow) it.
pub const fn default_redemption_scope_for_creator(
    creator_organization_id: i64,
) -> &'static str {
    if creator_organization_id == 0 {
        REDEMPTION_SCOPE_GLOBAL
    } else {
        REDEMPTION_SCOPE_CURRENT_ORGANIZATION
    }
}

/// The canonical persisted and API-facing redemption scope.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedemptionScopeConfig {
    pub mode: String,
    pub organization_ids: Vec<String>,
    pub city_codes: Vec<String>,
}

impl RedemptionScopeConfig {
    pub fn global() -> Self {
        Self {
            mode: REDEMPTION_SCOPE_GLOBAL.to_owned(),
            organization_ids: Vec::new(),
            city_codes: Vec::new(),
        }
    }

    /// Normalizes and validates the three offer fields.
    pub fn new(
        mode: &str,
        organization_ids: &[String],
        city_codes: &[String],
    ) -> Result<Self, CommerceServiceError> {
        let normalized_mode = match normalize_scope_token(mode).as_str() {
            "" | "GLOBAL" => REDEMPTION_SCOPE_GLOBAL,
            "SPECIFIED" | "SPECIFIED_ORGANIZATIONS" => REDEMPTION_SCOPE_SPECIFIED_ORGANIZATIONS,
            "CURRENT" | "CURRENT_ORGANIZATION" => REDEMPTION_SCOPE_CURRENT_ORGANIZATION,
            _ => return Err(CommerceServiceError::validation(
                "redemptionScope must be GLOBAL, SPECIFIED_ORGANIZATIONS, or CURRENT_ORGANIZATION",
            )),
        };
        let organizations = normalize_organization_ids(organization_ids)?;
        if normalized_mode == REDEMPTION_SCOPE_SPECIFIED_ORGANIZATIONS {
            if organizations.is_empty() {
                return Err(CommerceServiceError::validation(
                    "redemptionOrganizationIds must contain at least one organization when redemptionScope is SPECIFIED_ORGANIZATIONS",
                ));
            }
        } else if !organizations.is_empty() {
            return Err(CommerceServiceError::validation(
                "redemptionOrganizationIds is only allowed when redemptionScope is SPECIFIED_ORGANIZATIONS",
            ));
        }
        Ok(Self {
            mode: normalized_mode.to_owned(),
            organization_ids: organizations,
            city_codes: normalize_city_codes(city_codes)?,
        })
    }

    /// Checks the organization portion of the scope. City is checked separately
    /// because claiming a city-restricted coupon is allowed before a redemption
    /// city is known.
    pub fn organization_allows(
        &self,
        owner_organization_id: &str,
        current_organization_id: Option<&str>,
    ) -> bool {
        let current = organization_binding_id(current_organization_id);
        let owner = organization_binding_id(Some(owner_organization_id));
        match self.mode.as_str() {
            REDEMPTION_SCOPE_GLOBAL => true,
            REDEMPTION_SCOPE_CURRENT_ORGANIZATION => current == owner,
            REDEMPTION_SCOPE_SPECIFIED_ORGANIZATIONS => {
                self.organization_ids.iter().any(|id| id == &current)
            }
            _ => false,
        }
    }

    pub fn city_is_restricted(&self) -> bool {
        !self.city_codes.is_empty()
    }

    pub fn city_allows(&self, city_code: Option<&str>) -> bool {
        if !self.city_is_restricted() {
            return true;
        }
        let Some(city_code) = normalize_city_code(city_code.unwrap_or_default()) else {
            return false;
        };
        self.city_codes.iter().any(|allowed| allowed == &city_code)
    }
}

/// Normalizes an organization reference or city code for comparison/storage.
pub fn normalize_scope_token(value: &str) -> String {
    value.trim().to_uppercase()
}

/// The tenant-level sentinel used by the database and the IAM context.
pub fn organization_binding_id(organization_id: Option<&str>) -> String {
    organization_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| "0".to_owned())
}

fn normalize_city_code(value: &str) -> Option<String> {
    let value = normalize_scope_token(value);
    if value.is_empty()
        || value.chars().count() > REDEMPTION_SCOPE_MAX_TOKEN_CHARS
        || value.chars().any(char::is_control)
    {
        return None;
    }
    Some(value)
}

fn normalize_city_codes(values: &[String]) -> Result<Vec<String>, CommerceServiceError> {
    if values.len() > REDEMPTION_SCOPE_MAX_CITIES {
        return Err(CommerceServiceError::validation(format!(
            "redemptionCityCodes may contain at most {REDEMPTION_SCOPE_MAX_CITIES} entries"
        )));
    }
    let mut normalized = Vec::new();
    for value in values {
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        let Some(value) = normalize_city_code(value) else {
            return Err(CommerceServiceError::validation(
                "each redemption city code must be 1-64 characters without control characters",
            ));
        };
        if !normalized.contains(&value) {
            normalized.push(value);
        }
    }
    normalized.sort();
    Ok(normalized)
}

fn normalize_organization_ids(values: &[String]) -> Result<Vec<String>, CommerceServiceError> {
    if values.len() > REDEMPTION_SCOPE_MAX_ORGANIZATIONS {
        return Err(CommerceServiceError::validation(format!(
            "redemptionOrganizationIds may contain at most {REDEMPTION_SCOPE_MAX_ORGANIZATIONS} entries"
        )));
    }
    let mut normalized = Vec::new();
    for value in values {
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        if value.chars().count() > REDEMPTION_SCOPE_MAX_TOKEN_CHARS
            || !value
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        {
            return Err(CommerceServiceError::validation(
                "each redemption organization id must be 1-64 ASCII letters, digits, '-' or '_'",
            ));
        }
        if !normalized.iter().any(|existing| existing == value) {
            normalized.push(value.to_owned());
        }
    }
    normalized.sort();
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_scope_is_global_and_allows_tenant_level_redemption() {
        let scope = RedemptionScopeConfig::global();
        assert_eq!(scope.mode, "GLOBAL");
        assert!(scope.organization_allows("390920000000000001", Some("0")));
        assert!(scope.organization_allows("390920000000000001", None));
        assert!(scope.organization_allows("390920000000000001", Some("another-org")));
        assert!(scope.city_allows(None));
    }

    #[test]
    fn current_organization_is_decoupled_from_owner_organization() {
        let scope =
            RedemptionScopeConfig::new("CURRENT_ORGANIZATION", &[], &[]).expect("current scope");
        assert!(scope.organization_allows("org-a", Some("org-a")));
        assert!(!scope.organization_allows("org-a", Some("0")));
        assert!(!scope.organization_allows("org-a", Some("org-b")));
    }

    #[test]
    fn specified_organizations_support_multiple_ids_and_platform_sentinel() {
        let scope = RedemptionScopeConfig::new(
            "SPECIFIED_ORGANIZATIONS",
            &[
                " org-b ".to_owned(),
                "0".to_owned(),
                "org-a".to_owned(),
                "org-a".to_owned(),
            ],
            &[],
        )
        .expect("specified scope");
        assert_eq!(scope.organization_ids, vec!["0", "org-a", "org-b"]);
        assert!(scope.organization_allows("org-owner", None));
        assert!(scope.organization_allows("org-owner", Some("org-a")));
        assert!(!scope.organization_allows("org-owner", Some("org-c")));
    }

    #[test]
    fn city_scope_normalizes_and_requires_a_supported_city() {
        let scope = RedemptionScopeConfig::new(
            "GLOBAL",
            &[],
            &[
                " 110000 ".to_owned(),
                "shanghai".to_owned(),
                "SHANGHAI".to_owned(),
            ],
        )
        .expect("city scope");
        assert_eq!(scope.city_codes, vec!["110000", "SHANGHAI"]);
        assert!(scope.city_is_restricted());
        assert!(scope.city_allows(Some("shanghai")));
        assert!(scope.city_allows(Some("110000")));
        assert!(!scope.city_allows(None));
        assert!(!scope.city_allows(Some("330100")));
    }

    #[test]
    fn invalid_scope_combinations_are_rejected() {
        assert!(RedemptionScopeConfig::new("SPECIFIED_ORGANIZATIONS", &[], &[]).is_err());
        assert!(RedemptionScopeConfig::new("GLOBAL", &["org-a".to_owned()], &[]).is_err());
        assert!(RedemptionScopeConfig::new("OTHER", &[], &[]).is_err());
    }

    #[test]
    fn omitted_scope_defaults_by_creator_organization() {
        assert_eq!(
            default_redemption_scope_for_creator(0),
            REDEMPTION_SCOPE_GLOBAL
        );
        assert_eq!(
            default_redemption_scope_for_creator(390920000000000001),
            REDEMPTION_SCOPE_CURRENT_ORGANIZATION
        );
        assert_eq!(
            default_redemption_scope_for_creator(1),
            REDEMPTION_SCOPE_CURRENT_ORGANIZATION
        );
    }
}
