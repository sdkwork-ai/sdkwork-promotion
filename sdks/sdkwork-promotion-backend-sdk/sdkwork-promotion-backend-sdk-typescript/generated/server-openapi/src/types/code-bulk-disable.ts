import type { CodeBulkDisableItem } from './code-bulk-disable-item';

export interface CodeBulkDisable {
  items: CodeBulkDisableItem[];
  rejectedIds: string[];
  disabledCount: string;
  skippedCount: string;
}
