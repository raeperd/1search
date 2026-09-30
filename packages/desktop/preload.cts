import { contextBridge, ipcRenderer } from "electron";

contextBridge.exposeInMainWorld("desktop", {
  dismiss: (): Promise<void> => ipcRenderer.invoke("launcher:dismiss"),
});
