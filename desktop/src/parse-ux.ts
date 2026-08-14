export interface SourceSpan {
  start: number;
  end: number;
}

export interface ParseErrorPresentation {
  message: string;
  sourceLine: string;
  marker: string;
}

export function friendlyParseMessage(raw: string): string {
  const message = raw.replace(/\s*at bytes?\s+\d+(?:\.\.\d+)?\s*$/i, "").trim();
  if (/unexpected end of input.*expected (an )?expression/i.test(message)) {
    return "Expected an expression here.";
  }
  if (/unexpected .*expected (an )?expression/i.test(message)) {
    const token = message.match(/unexpected ([^;]+)/i)?.[1];
    return token === undefined
      ? "Expected an expression at the marked position."
      : `Expected an expression before ${token}.`;
  }
  if (/expected ['\"]?\)['\"]?/i.test(message)) {
    return "Expected a closing parenthesis here.";
  }
  if (/expected end of input/i.test(message)) {
    return "Unexpected extra input after a complete formula.";
  }
  if (/invalid|unexpected character|unrecognized/i.test(message)) {
    return "This character is not part of TinyLogic formula syntax.";
  }
  return message.length === 0 ? "The formula could not be parsed." : message;
}

export function presentParseError(
  source: string,
  rawMessage: string,
  span: SourceSpan | undefined,
): ParseErrorPresentation {
  if (span === undefined) {
    return { message: friendlyParseMessage(rawMessage), sourceLine: source, marker: "↑" };
  }

  const start = byteOffsetToCodeUnit(source, span.start);
  const end = Math.max(start, byteOffsetToCodeUnit(source, span.end));
  const lineStart = source.lastIndexOf("\n", Math.max(0, start - 1)) + 1;
  const nextLine = source.indexOf("\n", start);
  const lineEnd = nextLine === -1 ? source.length : nextLine;
  const sourceLine = source.slice(lineStart, lineEnd);
  const leading = [...source.slice(lineStart, start)].length;
  const marked = Math.max(1, [...source.slice(start, Math.min(end, lineEnd))].length);
  return {
    message: friendlyParseMessage(rawMessage),
    sourceLine,
    marker: `${" ".repeat(leading)}${"^".repeat(marked)}`,
  };
}

function byteOffsetToCodeUnit(source: string, requested: number): number {
  const target = Math.max(0, requested);
  let bytes = 0;
  let codeUnits = 0;
  for (const character of source) {
    if (bytes >= target) break;
    bytes += new TextEncoder().encode(character).length;
    codeUnits += character.length;
  }
  return codeUnits;
}
