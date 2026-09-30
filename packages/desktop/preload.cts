import { contextBridge, ipcRenderer } from "electron";

import type { Query, Selection, Reply } from "../core/protocol";

contextBridge.exposeInMainWorld("desktop", {
  query: (input: typeof Query.Type): Promise<Reply> => ipcRenderer.invoke("launcher:query", input),
  execute: (input: typeof Selection.Type): Promise<void> =>
    ipcRenderer.invoke("launcher:execute", input),
  dismiss: (): Promise<void> => ipcRenderer.invoke("launcher:dismiss"),
});
