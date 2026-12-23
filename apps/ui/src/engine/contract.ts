/** What the interface may ask the engine. The window and the page answer the same questions. */
export interface Engine {
  version(): Promise<string>;
}
