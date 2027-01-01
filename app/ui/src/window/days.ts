// Days, lengths and times on the trackballs' page, in words.

import type { BallCare, Board } from '../types.ts';
import type { Condition } from './conditions.ts';

const day = new Intl.DateTimeFormat(undefined, { month: 'short', day: 'numeric', timeZone: 'UTC' });
const dayAndYear = new Intl.DateTimeFormat(undefined, { year: 'numeric', month: 'short', day: 'numeric', timeZone: 'UTC' });

/** A date such as 2026-12-27, with its year if it's not this one. */
export function dayOf(date: string, today = new Date()): string {
  const at = new Date(`${date}T00:00:00Z`);
  return (at.getUTCFullYear() === today.getFullYear() ? day : dayAndYear).format(at);
}

/** How far a ball has rolled. */
export function lengthOf(mm: number): string {
  if (mm < 1000) return `${Math.round(mm / 10)} cm`;
  if (mm < 1_000_000) return `${(mm / 1000).toFixed(mm < 100_000 ? 1 : 0)} m`;
  return `${(mm / 1_000_000).toFixed(1)} km`;
}

export function timeOf(ms: number): string {
  const seconds = Math.round(ms / 1000);
  return seconds < 100 ? `${seconds} s` : `${Math.round(seconds / 60)} min`;
}

export const many = (days: number) => (days === 1 ? '1 day' : `${days} days`);

/** When a ball was cleaned. */
export function sinceOf({ days }: BallCare): string {
  if (days === null) return 'Never cleaned';
  return days === 0 ? 'Cleaned today' : `Cleaned ${many(days)} ago`;
}

export function dueOf({ dueInDays }: BallCare): string {
  if (dueInDays === null) return '';
  if (dueInDays === 0) return 'Due today';
  return dueInDays > 0 ? `Due in ${many(dueInDays)}` : `${many(-dueInDays)} overdue`;
}

export const dueWords = (due: string[]) => `${due.length > 1 ? 'Both trackballs' : due[0]}: cleaning due`;

/** How a board is, or that one of its balls should be cleaned if there's nothing worse. */
export function withDue(now: Condition, board: Board | undefined): Condition {
  const due = board?.trackballsDue ?? [];
  if (now.kind !== 'ready' || due.length === 0) return now;
  return { words: dueWords(due), kind: 'warn' };
}
