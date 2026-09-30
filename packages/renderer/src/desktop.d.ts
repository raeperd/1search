import type { Query, Selection, Reply } from "../../core/protocol";
export {};
declare global {
  interface Window {
    desktop: {
      dismiss(): Promise<void>;
      query(input: typeof Query.Type): Promise<Reply>;
      execute(input: typeof Selection.Type): Promise<void>;
    };
  }
}
