import type { ScheduleSettings } from "./types";

export type SchedulePeriod = "day" | "night";

export function parseHhmm(value: string): number | null {
  const trimmed = value.trim();
  const match = /^(\d{2}):(\d{2})$/.exec(trimmed);
  if (!match) return null;
  const hours = Number(match[1]);
  const minutes = Number(match[2]);
  if (!Number.isInteger(hours) || !Number.isInteger(minutes)) return null;
  if (hours > 23 || minutes > 59) return null;
  return hours * 60 + minutes;
}

export function formatHhmm(minutes: number): string {
  const wrapped = ((minutes % (24 * 60)) + 24 * 60) % (24 * 60);
  const hours = Math.floor(wrapped / 60);
  const mins = wrapped % 60;
  return `${String(hours).padStart(2, "0")}:${String(mins).padStart(2, "0")}`;
}

export function localMinutesNow(date = new Date()): number {
  return date.getHours() * 60 + date.getMinutes();
}

export function isNightWindow(nowMinutes: number, start: string, end: string): boolean {
  const startM = parseHhmm(start);
  const endM = parseHhmm(end);
  if (startM === null || endM === null || startM === endM) return false;
  if (startM < endM) return nowMinutes >= startM && nowMinutes < endM;
  return nowMinutes >= startM || nowMinutes < endM;
}

export function periodAt(schedule: ScheduleSettings, nowMinutes: number): SchedulePeriod | null {
  if (!schedule.enabled) return null;
  return isNightWindow(nowMinutes, schedule.nightStart, schedule.nightEnd) ? "night" : "day";
}

export function nextSwitchHhmm(schedule: ScheduleSettings, nowMinutes: number): string | null {
  const period = periodAt(schedule, nowMinutes);
  if (!period) return null;
  return period === "day" ? schedule.nightStart : schedule.nightEnd;
}

export function targetsDisplay(schedule: ScheduleSettings, displayId: string): boolean {
  return schedule.displayIds.length === 0 || schedule.displayIds.includes(displayId);
}
