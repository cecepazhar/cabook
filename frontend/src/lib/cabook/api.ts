import { invoke_cabookRead, invoke_cabookWrite } from '$lib/api/generated_bindings';
import type { PageQuery, PageView, Shelf, TodayCard } from './types';

export type WriteRequest = { op: string } & Record<string, unknown>;

export const readShelf = (): Promise<Shelf> => invoke_cabookRead({ op: 'shelf' });
export const readToday = (): Promise<{ date: string; cards: TodayCard[] }> => invoke_cabookRead({ op: 'today' });
export const readPage = (book: string, query: PageQuery): Promise<PageView> =>
  invoke_cabookRead({ op: 'page', book, query });
export const readDemo = (edition: string, query: PageQuery): Promise<PageView> =>
  invoke_cabookRead({ op: 'demo', edition, query });
export const readMonths = (year: number): Promise<{
  year: number;
  months: {
    month: number;
    start: string;
    estimated: string;
    length: number;
    borderline: boolean;
    confirmed: boolean;
  }[];
}> => invoke_cabookRead({ op: 'months', year });

export const write = (request: WriteRequest): Promise<any> => invoke_cabookWrite(request);
