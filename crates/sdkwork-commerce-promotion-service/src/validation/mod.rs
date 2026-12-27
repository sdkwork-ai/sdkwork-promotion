use sdkwork_contract_service::CommerceServiceError;

pub fn require_non_empty(field: &str, value: &str) -> Result<(), CommerceServiceError> {
    if value.trim().is_empty() {
        return Err(CommerceServiceError::validation(format!(
            "{field} is required"
        )));
    }

    Ok(())
}

/// Requires an already-resolved, non-blank organization scope.
///
/// Login scope is resolved once at the request boundary: a `TENANT` login
/// binds `"0"` and an `ORGANIZATION` login binds its positive organization id.
/// A missing or blank value is never interpreted as the tenant-global sentinel.
pub fn require_organization_id(
    organization_id: Option<&str>,
) -> Result<String, CommerceServiceError> {
    organization_id
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| CommerceServiceError::validation("organization_id is required"))
}
