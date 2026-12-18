export interface Options {
  instrument?: 'targets' | 'rhythm' | 'wrapping'
  webmcp?: boolean
}
export function define(): void
export function mount(options?: Options): HTMLElement
export function unmount(): void
