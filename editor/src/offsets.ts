/** Width of one character: UTF-16 code units and UTF-8 bytes. */
interface Width {
  units: number;
  bytes: number;
}

function widthAt(text: string, index: number): Width {
  const code = text.charCodeAt(index);
  if (code < 0x80) {
    return { units: 1, bytes: 1 };
  }
  if (code < 0x800) {
    return { units: 1, bytes: 2 };
  }
  const next = text.charCodeAt(index + 1);
  if (code >= 0xd800 && code <= 0xdbff && next >= 0xdc00 && next <= 0xdfff) {
    return { units: 2, bytes: 4 };
  }
  return { units: 1, bytes: 3 };
}

/** Number of bytes `text` takes in UTF-8. A lone surrogate counts as three, like U+FFFD. */
export function utf8Length(text: string): number {
  let bytes = 0;
  for (let index = 0; index < text.length; ) {
    const width = widthAt(text, index);
    bytes += width.bytes;
    index += width.units;
  }
  return bytes;
}

/**
 * The UTF-16 index in `text` of the UTF-8 byte offset `bytes`.
 * Offsets past the end give the length; offsets inside a character give its start.
 */
export function indexAtByte(text: string, bytes: number): number {
  let used = 0;
  for (let index = 0; index < text.length; ) {
    const width = widthAt(text, index);
    if (used + width.bytes > bytes) {
      return index;
    }
    used += width.bytes;
    index += width.units;
  }
  return text.length;
}
