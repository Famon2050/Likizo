export interface Mapping { email: string; staffNo: string; leaveType: string; start: string; end: string; reason: string }
export interface GoogleStatus {
  clientId: string;
  hasSecret: boolean;
  ready: boolean;
  builtIn: boolean;
  linkedEmail: string | null;
  formsEmail: string | null;
  form: { id: string; title: string; link: string; questions: { id: string; title: string }[] } | null;
  mapping: Mapping;
  lastCheck: string | null;
}
