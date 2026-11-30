export declare function record<T = unknown>(options: {
  emit: (event: T, isCheckout?: boolean) => void;
  [key: string]: unknown;
}): (() => void) | undefined;
