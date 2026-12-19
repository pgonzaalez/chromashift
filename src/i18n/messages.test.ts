import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { messages, translate, type MessageKey } from "./messages";

describe("messages", () => {
  it("keeps Spanish and English complete", () => {
    const esKeys = Object.keys(messages.es).sort();
    const enKeys = Object.keys(messages.en).sort();
    assert.deepEqual(enKeys, esKeys);
    for (const key of esKeys) {
      assert.ok(messages.es[key as MessageKey].trim().length > 0);
      assert.ok(messages.en[key as MessageKey].trim().length > 0);
    }
  });

  it("defaults the catalog to Spanish and interpolates values", () => {
    assert.equal(translate("es", "nav.perApp"), "Por aplicación");
    assert.equal(translate("es", "pending.confirm"), "Confirmar y aplicar");
    assert.equal(translate("es", "safety.title"), "¿Mantener estos cambios?");
    assert.equal(translate("en", "safety.title"), "Keep these changes?");
    assert.equal(translate("es", "display.resetAll"), "Aplicar neutro a todas las pantallas");
    assert.equal(
      translate("en", "updates.upToDate", { version: "0.3.0" }),
      "You're up to date (v0.3.0)",
    );
  });
});
