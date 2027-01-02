// What was asked for on the phone and what became of it. No screen code here, so it can be tested.
export type Op =
  | { id: string; at: string; label: string; kind: "decide"; application: string; decision: "Approved" | "Rejected"; reason: string }
  | { id: string; at: string; label: string; kind: "intake"; employee: string; leaveType: string; start: string; end: string; reason: string; grant: boolean };
export interface Finished { id: string; label: string; ok: boolean; message: string }
export interface Box { waiting: Op[]; finished: Finished[] }

/** Moves what the computer has answered from waiting to finished. */
export function settle(box: Box, done: { id: string; ok: boolean; message: string }[]): Box {
  const answers = new Map(done.map((d) => [d.id, d]));
  const answered = box.waiting.filter((o) => answers.has(o.id)).map((o) => ({ id: o.id, label: o.label, ok: answers.get(o.id)!.ok, message: answers.get(o.id)!.message }));
  return { waiting: box.waiting.filter((o) => !answers.has(o.id)), finished: [...answered.reverse(), ...box.finished].slice(0, 20) };
}
