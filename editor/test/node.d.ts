/** The parts of Node's test runner the tests use (no `@types/node` dependency). */
declare module "node:test" {
  export function test(name: string, run: () => void | Promise<void>): Promise<void>;
}

/** The parts of Node's strict assertions the tests use. */
declare module "node:assert/strict" {
  interface Assert {
    equal(actual: unknown, expected: unknown, message?: string): void;
    deepEqual(actual: unknown, expected: unknown, message?: string): void;
    ok(value: unknown, message?: string): void;
  }
  const assert: Assert;
  export default assert;
}

/** The part of Node's file system API the tests use, to read the bundled dictionaries. */
declare module "node:fs" {
  export function readFileSync(path: string): Uint8Array;
}
