export interface CodeBulkDisableRequest {
  codeIds: string[];
  action: 'disable';
  reason: string;
}
