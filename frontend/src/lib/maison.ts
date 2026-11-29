export type PersonFields = {
  name: string; birth_date: string; cpf: string | null; email: string | null; phone: string | null;
};
export type Person = PersonFields & { id: string };
export type Kind = 'recurring' | 'workshop' | 'private';
export type Group = {
  id: string; name: string; kind: Kind; category: 'infantil' | 'adulto'; cents: number;
  teacher_id: string | null; weekdays: number[]; start_date: string | null;
  end_date: string | null; starts: string; ends: string;
};
export type Enrollment = {
  id: string; student_id: string; group_id: string; kind: Kind; plan: string; days: string;
  hours: string; cents: number; payment_method: string; confirmed: boolean; created_at: string;
  private_days: number | null; notes: string; accepted_terms: boolean; image_consent: boolean;
};
export type Registration = { person_id: string; guardian_id: string | null; fee_cents: number };
export type Account = { id: string; name: string; responsible_id: string };
export type Status = 'Paga' | 'Pendente' | 'Vencida';
export type Charge = {
  id: string; enrollment_id: string; student_id: string; payer_id: string; account_id: string;
  description: string; due: string;
  service_start: string; service_end: string; cents: number; discount: number; net: number; status: Status;
  payment: null | {
    received_on: string; method: string; filename: string;
    corrections: { id: string; from_charge_id: string; to_charge_id: string; operator: string; reason: string; corrected_at: string }[];
  };
};
export type Workspace = {
  today: string; agenda_day: string; agenda: Group[]; private_windows: Group[];
  people: Person[]; teachers: { person_id: string }[]; groups: Group[];
  registrations: Registration[]; enrollments: Enrollment[]; accounts: Account[];
  memberships: { person_id: string; account_id: string }[];
  charges: Charge[]; totals: Record<Status, number>; settings: { start_day: number; trial_price_cents: number | null };
  cycle: [string, string];
};

export type Save = (path: string, method: string, body?: unknown, message?: string) => Promise<boolean>;
export const kinds = { recurring: 'Recorrente', workshop: 'Workshop', private: 'Aula particular' };
export const weekdays = ['Seg', 'Ter', 'Qua', 'Qui', 'Sex', 'Sáb', 'Dom'];
export const methods = ['PIX', 'Cartão de débito', 'Cartão de crédito'];
const currency = new Intl.NumberFormat('pt-BR', { style: 'currency', currency: 'BRL' });
export const money = (cents: number) => currency.format(cents / 100);
export const shortDate = (day: string) => day.slice(0, 10).split('-').reverse().join('/');
export const daysLabel = (group: Group) => group.kind === 'recurring'
  ? group.weekdays.map((day) => weekdays[day]).join(', ')
  : `${shortDate(group.start_date ?? '')} a ${shortDate(group.end_date ?? '')}`;
export const blankPerson = (): PersonFields => ({ name: '', birth_date: '', cpf: '', email: '', phone: '' });
export const personInput = ({ name, birth_date, cpf, email, phone }: PersonFields) =>
  ({ name, birth_date, cpf, email, phone });
export type Choice = { mode: 'new' | 'existing'; id: string; fields: PersonFields };
export const blankChoice = (): Choice => ({ mode: 'new', id: '', fields: blankPerson() });
export const choiceInput = (choice: Choice) => choice.mode === 'existing'
  ? { person_id: choice.id } : { person: personInput(choice.fields) };
export const personName = (workspace: Workspace, id: string | null) =>
  workspace.people.find((person) => person.id === id)?.name ?? '—';
export const includesWords = (value: string, ...fields: (string | null | undefined)[]) => {
  const normalize = (text: string) => text.toLocaleLowerCase('pt-BR').normalize('NFD').replace(/\p{Diacritic}/gu, '');
  const haystack = normalize(fields.filter(Boolean).join(' '));
  return normalize(value).trim().split(/\s+/).every((word) => haystack.includes(word));
};
export const changeDay = (day: string, offset: number) => {
  const value = new Date(`${day}T00:00:00Z`);
  value.setUTCDate(value.getUTCDate() + offset);
  return value.toISOString().slice(0, 10);
};
export const dateDistance = (from: string, to: string) =>
  (Date.parse(to) - Date.parse(from)) / 86_400_000;

export async function api<T>(path: string, method = 'GET', body?: unknown): Promise<T> {
  const headers = new Headers({ 'x-maison-request': '1' });
  if (body !== undefined && !(body instanceof FormData)) headers.set('Content-Type', 'application/json');
  const response = await fetch(`/api/${path}`, {
    method, headers, body: body instanceof FormData ? body : JSON.stringify(body), cache: 'no-store'
  });
  if (!response.ok) {
    const data = await response.json().catch(() => null);
    const detail = data?.detail;
    const message = Array.isArray(detail)
      ? [...new Set(detail.map((item) => item.msg as string))].join('; ')
      : detail;
    throw new Error(message || `A operação não foi concluída (${response.status}).`);
  }
  return response.status === 204 ? undefined as T : response.json();
}
