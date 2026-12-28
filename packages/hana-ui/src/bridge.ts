export interface HanaReply {
  kind: 'say' | 'proposal' | 'done' | 'open' | 'consent';
  message?: string;
  /** A proposal to confirm, or a finished change that can be undone. */
  id?: string;
  page?: string;
  book?: string;
  /** For consent: where it would be sent, and exactly what. */
  to?: string;
  payload?: unknown;
}

/** What the host application does for Hana. Nothing is written before `confirm`. */
export interface HanaBridge {
  ask(text: string): Promise<HanaReply>;
  confirm(id: string): Promise<HanaReply>;
  cancel(id: string): Promise<unknown>;
  undo(id: string): Promise<HanaReply>;
  consent(): Promise<unknown>;
}

/** Horizontal sprite strips of 128x128 frames: idle 4, talk 6, done 6. */
export interface HanaSprites {
  idle: string;
  talk: string;
  done: string;
}
