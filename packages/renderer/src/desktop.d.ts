export {};
declare global {
  interface Window {
    desktop: { dismiss(): Promise<void> };
  }
}
