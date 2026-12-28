export interface RecoveryState { email: string; emailVerified: boolean; question: string; hasPrintedCode: boolean; }

export interface SetupState {
  complete: boolean;
  step: number;
  fullName: string; email: string; position: string; phone: string; address: string;
  orgName: string; orgLocation: string; orgEmail: string; licenceNo: string; logo: string;
  emailConfigured: boolean;
  recovery: RecoveryState;
}

/** At least one way back in exists. */
export const hasRecovery = (r: RecoveryState) => r.emailVerified || r.hasPrintedCode;
