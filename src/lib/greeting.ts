/** The words on the sign-in screen. Nothing else in the app greets. */

const PARTS = [
  { until: 5, hello: "Still up", swahili: "Usiku mwema", notes: [
    "Late one tonight. Do what is urgent and leave the rest for daylight.",
    "The office is quiet. A good time for one small task, then rest.",
    "Burning the midnight oil? Your records are exactly where you left them.",
  ] },
  { until: 12, hello: "Good morning", swahili: "Habari za asubuhi", notes: [
    "A fresh day. Start with Intake to see who is waiting for an answer.",
    "Tea first, then leave requests. Both deserve your attention.",
    "New day, clean desk. Let's see who is in and who is away.",
    "Someone may be waiting on a yes. Intake is a good place to begin.",
  ] },
  { until: 17, hello: "Good afternoon", swahili: "Habari za mchana", notes: [
    "Halfway through. A quick look at Absence keeps returns on track.",
    "Welcome back. Let's finish what the morning started.",
    "Good time to check the calendar before anyone plans next week.",
  ] },
  { until: 24, hello: "Good evening", swahili: "Habari za jioni", notes: [
    "Wrapping up? Confirm today's returns before you go.",
    "One last look, and tomorrow starts lighter.",
    "End of the day. Is this week's backup done?",
  ] },
];

export interface Greeting { title: string; swahili: string; note: string; }

/** `pick` is between 0 and 1 and chooses the note, so one visit keeps one message. */
export function greeting(now: Date, name: string, pick: number): Greeting {
  const part = PARTS.find((p) => now.getHours() < p.until)!;
  const day = now.getDay();
  const notes = [...part.notes];
  if (day === 1 && part.hello === "Good morning") notes.push("A new week. Check who is back today and who is starting leave.");
  if (day === 5) notes.push("It is Friday. Sort out Monday's absences before the weekend.");
  if (day === 0 || day === 6) notes.push("Working on the weekend? Be quick, then go and enjoy it.");
  const first = name.trim().split(/\s+/)[0] ?? "";
  const shown = first && first === first.toUpperCase() ? first[0] + first.slice(1).toLowerCase() : first;
  return {
    title: shown ? `${part.hello}, ${shown}` : part.hello,
    swahili: part.swahili,
    note: notes[Math.min(notes.length - 1, Math.floor(pick * notes.length))],
  };
}

export type Scene = "savanna" | "light" | "graphite";

/** The picture behind the greeting follows the time of day: sunrise and sunset on the savannah,
 *  the bright office through the day, the misty mountains at night. */
export function scene(now: Date): Scene {
  const h = now.getHours();
  if (h >= 5 && h < 12) return "savanna";
  if (h >= 12 && h < 17) return "light";
  if (h >= 17 && h < 19) return "savanna";
  return "graphite";
}
