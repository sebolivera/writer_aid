/** Parses `json`, or gives `undefined` when it is not valid JSON. */
export function parseJson(json: string): unknown {
  try {
    return JSON.parse(json);
  } catch {
    return undefined;
  }
}

/** Parses `json` as an object, or gives an empty one. */
export function parseObject(json: string): object {
  const value = parseJson(json);
  return typeof value === "object" && value !== null && !Array.isArray(value) ? value : {};
}

/** The own property `key` of a parsed JSON value, if it is an object that has one. */
export function field(value: unknown, key: string): unknown {
  if (typeof value !== "object" || value === null || !Object.hasOwn(value, key)) {
    return undefined;
  }
  return Reflect.get(value, key);
}
