import '@testing-library/jest-dom';

// Mock IntersectionObserver for Reveal component tests
if (typeof window !== 'undefined') {
  window.IntersectionObserver = class IntersectionObserver {
    private callback: IntersectionObserverCallback;

    constructor(callback: IntersectionObserverCallback) {
      this.callback = callback;
    }

    observe() {
      // Mock observe - trigger intersection immediately for tests
      setTimeout(() => {
        this.callback(
          [{ isIntersecting: true } as IntersectionObserverEntry],
          this as unknown as IntersectionObserver
        );
      }, 0);
    }

    unobserve() {}
    disconnect() {}

    get root() { return null; }
    get rootMargin() { return ''; }
    get thresholds() { return []; }
    takeRecords() { return []; }
  };
}
