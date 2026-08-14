import { describe, expect, it } from "vitest";

import { friendlyParseMessage, presentParseError } from "./parse-ux";

describe("parse error presentation", () => {
  it("turns implementation-oriented parser text into a direct explanation", () => {
    expect(friendlyParseMessage("unexpected end of input; expected expression")).toBe(
      "Expected an expression here.",
    );
    expect(friendlyParseMessage("unexpected '('; expected end of input")).toBe(
      "Unexpected extra input after a complete formula.",
    );
  });

  it("maps UTF-8 byte spans to a visible character marker", () => {
    expect(presentParseError("p → q ∧", "unexpected end of input; expected expression", { start: 11, end: 11 })).toEqual({
      message: "Expected an expression here.",
      sourceLine: "p → q ∧",
      marker: "       ^",
    });
  });

  it("limits the excerpt to the affected line", () => {
    expect(presentParseError("p -> q\n& r", "unexpected '&'; expected expression", { start: 7, end: 8 })).toEqual({
      message: "Expected an expression before '&'.",
      sourceLine: "& r",
      marker: "^",
    });
  });
});
