// Shapes of the views the core returns (crates/caf-core/src/cabook).

export interface Text {
  id: string;
  en?: string;
}

export interface Option {
  key: string;
  label: Text;
}

export type FieldType =
  | 'check' | 'number' | 'money' | 'percent' | 'text' | 'longtext' | 'date'
  | 'time' | 'choice' | 'multi' | 'rating' | 'person' | 'ref';

export interface Field {
  key: string;
  label: Text;
  type: FieldType;
  required?: boolean;
  unit?: string;
  min?: number;
  max?: number;
  options?: Option[];
  computed: boolean;
  custom: boolean;
  show_if?: { field: string; eq: string };
}

export interface Address {
  block: string;
  period: string;
  person: string;
  item: string;
  field: string;
}

export type Value = string | string[] | null;

export interface Cell {
  at: Address;
  field: Field;
  value: Value;
  off: boolean;
  states?: { key: string; label: Text; counts: boolean }[];
  placeholder?: string | null;
}

export interface Head {
  key: string;
  label: Text;
  hidden?: boolean;
  custom?: boolean;
  day?: number;
  date?: string;
  field?: Field;
}

export interface Period {
  key: string;
  kind: string;
  from: string | null;
  to: string | null;
  hijri: { year: number; month: number | null; day: number | null } | null;
}

export interface Person {
  id: string;
  name: string;
  role: string;
  hidden: boolean;
}

export interface Result {
  person: string | null;
  value: Value;
}

/** One block of a page. The keys present depend on `type`. */
export interface Block {
  id: string;
  ref: string;
  type: string;
  title?: Text | null;
  help?: Text | null;
  perPerson: boolean;
  // people
  people?: Person[];
  roles?: Option[];
  // text
  body?: Text;
  // grid
  source?: string;
  rows?: any;
  cols?: Head[];
  cells?: any;
  list?: string | null;
  addField?: boolean;
  // table
  columns?: Field[];
  totals?: { column: string; op: string; value: string | null }[];
  person?: string;
  period?: string;
  // schedule
  fields?: Field[];
  slots?: { slot: string; cells: Cell[] }[];
  // calendar
  days?: {
    date: string;
    weekday: number;
    hijri: { year: number; month: number; day: number } | null;
    marks: { label: Text; title: Value }[];
  }[];
  // chart
  kind?: 'line' | 'bar';
  x?: string;
  series?: { label: Text; person: string | null; points: { x: Period; y: Value }[] }[];
  // summary
  tiles?: { label: Text; format: string; results: Result[] }[];
  // goal
  target?: Value;
  progress?: Value;
  unit?: Text | null;
  format?: string;
  // reading
  items?: {
    key: string;
    title: Text;
    arabic?: string;
    latin?: string;
    body: Text;
    question?: Text;
    refs: { type: string; surah?: number; ayah?: string; text?: string }[];
  }[];
  // calculator
  inputs?: Cell[];
  outputs?: { key: string; label: Text; format: string; unit?: string | null; value: Value }[];
  note?: Text | null;
}

export interface PageView {
  page: string;
  title: Text;
  kind: string;
  period: Period;
  index: number;
  count: number;
  previous: string | null;
  next: string | null;
  today: string | null;
  people: Person[];
  person: string;
  print: { papers: string[]; orientation: string; blank: boolean };
  blocks: Block[];
  writable: boolean;
  demo: boolean;
  bookTitle: string;
}

export interface PageQuery {
  page: string;
  period?: string | null;
  date?: string | null;
  person?: string | null;
  show_hidden?: boolean;
}

export type Status = 'licensed' | 'expired' | 'needs_online' | 'not_licensed';

export interface ShelfEdition {
  key: string;
  version: string;
  sku: string;
  title: Text;
  subtitle: Text;
  accent: string;
  hijri: boolean;
  roles: Option[];
  status: Status;
  free: boolean;
  sections: { key: string; title: Text; pages: { key: string; title: Text; period: string }[] }[];
  books: { id: string; title: string }[];
}

export interface Shelf {
  editions: ShelfEdition[];
  missing: { id: string; title: string; edition: string }[];
  refused: string[];
}

export interface TodayCard {
  book: string;
  bookTitle: string;
  edition: string;
  page: string;
  title: Text;
  accent: string;
  period: string;
  date: string;
  daysUntil: number;
  offSeason?: Block[];
  status: Status;
  done?: number;
  total?: number;
  yesterday?: string;
}

export interface LibraryDocument {
  id: string;
  title: string;
  size: number;
  pages: number | null;
  lastPage: number;
  view: unknown;
}

export interface ReaderNote {
  id: string;
  kind: 'bookmark' | 'highlight' | 'note';
  page: number;
  color: string | null;
  quote: string | null;
  anchor: [number, number, number, number][] | null;
  body: string;
}
