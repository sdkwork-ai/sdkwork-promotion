use axum::http::{HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use sdkwork_contract_service::CommerceServiceError;
use sdkwork_utils_rust::{
    PageInfo, PageMode, SdkWorkApiResponse, SdkWorkPageData, SdkWorkProblemDetail,
    SdkWorkProblemRouting, SdkWorkResourceData, SdkWorkResultCode,
};
use sdkwork_web_core::WebRequestContext;

pub fn resolve_trace_id(context: Option<&WebRequestContext>) -> String {
    context
        .map(WebRequestContext::resolved_trace_id)
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| sdkwork_utils_rust::uuid())
}

fn problem_routing(context: Option<&WebRequestContext>) -> SdkWorkProblemRouting {
    context
        .map(WebRequestContext::problem_routing)
        .unwrap_or_default()
}

fn problem_for_context(
    context: Option<&WebRequestContext>,
    status: StatusCode,
    result_code: SdkWorkResultCode,
    detail: impl Into<String>,
) -> Response {
    let trace_id = resolve_trace_id(context);
    let problem = SdkWorkProblemDetail::platform_enriched(
        result_code,
        detail,
        trace_id.clone(),
        problem_routing(context),
    );
    attach_trace_header((status, Json(problem)).into_response(), &trace_id)
}

pub fn success_item<T: serde::Serialize>(context: Option<&WebRequestContext>, item: T) -> Response {
    let trace_id = resolve_trace_id(context);
    let envelope = SdkWorkApiResponse::success(SdkWorkResourceData { item }, trace_id.clone());
    attach_trace_header((StatusCode::OK, Json(envelope)).into_response(), &trace_id)
}

pub fn success_items<T: serde::Serialize>(
    context: Option<&WebRequestContext>,
    items: Vec<T>,
    page: i64,
    page_size: i64,
) -> Response {
    let trace_id = resolve_trace_id(context);
    let envelope = SdkWorkApiResponse::success(
        SdkWorkPageData {
            items,
            page_info: PageInfo {
                mode: PageMode::Offset,
                page: Some(page as i32),
                page_size: Some(page_size as i32),
                total_items: None,
                total_pages: None,
                next_cursor: None,
                has_more: None,
            },
        },
        trace_id.clone(),
    );
    attach_trace_header((StatusCode::OK, Json(envelope)).into_response(), &trace_id)
}

pub fn map_service_error(
    context: Option<&WebRequestContext>,
    error: CommerceServiceError,
) -> Response {
    if let Some(failure) = error.promotion_code_redemption_failure() {
        let status = StatusCode::from_u16(failure.http_status())
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        return problem_with_presentation(
            context,
            &resolve_trace_id(context),
            status,
            failure.code(),
            failure.title(),
            failure.detail(),
            failure.i18n_key(),
        );
    }
    let (status, result_code, detail) = match error.code() {
        "validation" => (
            StatusCode::BAD_REQUEST,
            SdkWorkResultCode::ValidationError,
            error.message().to_string(),
        ),
        "not-found" => (
            StatusCode::NOT_FOUND,
            SdkWorkResultCode::NotFound,
            error.message().to_string(),
        ),
        "conflict" => (
            StatusCode::CONFLICT,
            SdkWorkResultCode::Conflict,
            error.message().to_string(),
        ),
        "unauthorized" => (
            StatusCode::UNAUTHORIZED,
            SdkWorkResultCode::AuthenticationRequired,
            error.message().to_string(),
        ),
        "invalid-state" => (
            StatusCode::UNPROCESSABLE_ENTITY,
            SdkWorkResultCode::UnprocessableEntity,
            error.message().to_string(),
        ),
        _ => (
            StatusCode::INTERNAL_SERVER_ERROR,
            SdkWorkResultCode::InternalError,
            error.message().to_string(),
        ),
    };
    problem_for_context(context, status, result_code, detail)
}

/// Builds a `ProblemDetail` for one registered coupon-redemption domain code.
///
/// The numeric code, HTTP status, title, user-safe detail, and localization key
/// all come from the shared catalog, so the app API never reconstructs the
/// presentation from human-readable messages.
fn problem_with_presentation(
    context: Option<&WebRequestContext>,
    trace_id: &str,
    status: StatusCode,
    code: i32,
    title: &str,
    detail: &str,
    i18n_key: &str,
) -> Response {
    let problem = domain_problem_detail(
        context,
        trace_id,
        status,
        code,
        title,
        detail,
        i18n_key,
    );
    attach_trace_header((status, Json(problem)).into_response(), trace_id)
}

fn domain_problem_detail(
    context: Option<&WebRequestContext>,
    trace_id: &str,
    status: StatusCode,
    code: i32,
    title: &str,
    detail: &str,
    i18n_key: &str,
) -> SdkWorkProblemDetail {
    SdkWorkProblemDetail {
        problem_type: format!("https://docs.sdkwork.com/problems/{code}"),
        title: title.to_owned(),
        status: status.as_u16(),
        detail: Some(detail.to_owned()),
        instance: None,
        code,
        trace_id: trace_id.to_owned(),
        operation_id: None,
        i18n_key: Some(i18n_key.to_owned()),
    }
    .with_routing(problem_routing(context))
}

pub fn unauthorized(context: Option<&WebRequestContext>, detail: impl Into<String>) -> Response {
    problem_for_context(
        context,
        StatusCode::UNAUTHORIZED,
        SdkWorkResultCode::AuthenticationRequired,
        detail,
    )
}

pub fn validation(context: Option<&WebRequestContext>, detail: impl Into<String>) -> Response {
    problem_for_context(
        context,
        StatusCode::BAD_REQUEST,
        SdkWorkResultCode::ValidationError,
        detail,
    )
}

pub fn not_found(context: Option<&WebRequestContext>, detail: impl Into<String>) -> Response {
    problem_for_context(
        context,
        StatusCode::NOT_FOUND,
        SdkWorkResultCode::NotFound,
        detail,
    )
}

fn attach_trace_header(response: Response, trace_id: &str) -> Response {
    let mut response = response;
    if let Ok(value) = HeaderValue::from_str(trace_id) {
        response
            .headers_mut()
            .insert(HeaderName::from_static("x-sdkwork-trace-id"), value);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdkwork_contract_service::PromotionCodeRedemptionFailure;

    #[test]
    fn coupon_failure_problem_preserves_code_status_detail_and_i18n() {
        let failure = PromotionCodeRedemptionFailure::CodeOrganizationMismatch;
        let status = StatusCode::from_u16(failure.http_status()).expect("supported status");
        let problem = domain_problem_detail(
            None,
            "trace-coupon",
            status,
            failure.code(),
            failure.title(),
            failure.detail(),
            failure.i18n_key(),
        );
        assert_eq!(problem.code, 61102);
        assert_eq!(problem.status, 409);
        assert_eq!(problem.title, failure.title());
        assert_eq!(problem.detail.as_deref(), Some(failure.detail()));
        assert_eq!(problem.i18n_key.as_deref(), Some("errors.result.61102"));
        assert_eq!(problem.trace_id, "trace-coupon");
        assert_eq!(problem.problem_type, "https://docs.sdkwork.com/problems/61102");
    }
}
