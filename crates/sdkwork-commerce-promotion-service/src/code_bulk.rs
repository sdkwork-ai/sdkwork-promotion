//! Code-pool bulk commands. Targets are explicit ids, never a filter or a wildcard.
use crate::backend_admin::{code_disable_decision, validate_stop_loss_reason};
use sdkwork_contract_service::CommerceServiceError;

pub const CODE_BULK_DISABLE_AUDIT_ACTION: &str = "codes.bulk_disable";
pub const CODE_BULK_MAX_TARGETS: usize = 200;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CodeBulkAction {
    Disable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PromotionCodeBulkInput {
    pub code_ids: Vec<String>,
    pub action: CodeBulkAction,
    pub reason: String,
}

impl PromotionCodeBulkInput {
    pub fn validate(&self) -> Result<String, CommerceServiceError> {
        if self.code_ids.is_empty() || self.code_ids.len() > CODE_BULK_MAX_TARGETS {
            return Err(CommerceServiceError::validation(
                "codeIds must contain 1 to 200 targets",
            ));
        }
        for (i, id) in self.code_ids.iter().enumerate() {
            if id.is_empty()
                || id.len() > 32
                || !id.bytes().all(|b| b.is_ascii_digit())
                || id.starts_with('0')
            {
                return Err(CommerceServiceError::validation(
                    "codeIds must be decimal ids",
                ));
            }
            if self.code_ids[..i].contains(id) {
                return Err(CommerceServiceError::validation("codeIds must be unique"));
            }
        }
        validate_stop_loss_reason(&self.reason)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PromotionCodeBulkItem {
    pub code_id: String,
    pub status: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PromotionCodeBulkOutcome {
    pub items: Vec<PromotionCodeBulkItem>,
    pub rejected_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CodeBulkDisposition {
    Eligible,
    AlreadyDisabled,
    Claimed,
    NotActive,
}

/// A stale-version or claimed target is reported individually rather than aborting siblings.
pub fn bulk_disable_disposition(status: &str, claimed_quantity: i64) -> CodeBulkDisposition {
    if status == "disabled" {
        return CodeBulkDisposition::AlreadyDisabled;
    }
    match code_disable_decision(status, claimed_quantity) {
        Ok(()) => CodeBulkDisposition::Eligible,
        Err(_) if claimed_quantity > 0 => CodeBulkDisposition::Claimed,
        Err(_) => CodeBulkDisposition::NotActive,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bulk_targets_are_bounded_unique_decimal_ids() {
        let valid = PromotionCodeBulkInput {
            code_ids: vec!["10".into(), "2".into()],
            action: CodeBulkAction::Disable,
            reason: "Leaked".into(),
        };
        assert_eq!(valid.validate().unwrap(), "Leaked");
        for bad in [
            vec![],
            vec!["001".into()],
            vec!["-1".into()],
            vec!["42".into(), "42".into()],
        ] {
            assert!(PromotionCodeBulkInput {
                code_ids: bad,
                ..valid.clone()
            }
            .validate()
            .is_err());
        }
        assert!(PromotionCodeBulkInput {
            code_ids: vec!["1".into(); 201],
            ..valid
        }
        .validate()
        .is_err());
    }
    #[test]
    fn bulk_keeps_claim_and_active_pool_guards() {
        assert_eq!(
            bulk_disable_disposition("active", 0),
            CodeBulkDisposition::Eligible
        );
        assert_eq!(
            bulk_disable_disposition("active", 1),
            CodeBulkDisposition::Claimed
        );
        assert_eq!(
            bulk_disable_disposition("disabled", 0),
            CodeBulkDisposition::AlreadyDisabled
        );
        assert_eq!(
            bulk_disable_disposition("expired", 0),
            CodeBulkDisposition::NotActive
        );
    }
}
