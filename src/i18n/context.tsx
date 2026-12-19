import { createContext, useContext, type ReactNode } from "react";
import { translate, type Language, type MessageKey } from "./messages";

type I18nValue = {
  language: Language;
  t: (key: MessageKey, vars?: Record<string, string | number>) => string;
};

const I18nContext = createContext<I18nValue>({
  language: "es",
  t: (key, vars) => translate("es", key, vars),
});

export function I18nProvider({
  language,
  children,
}: {
  language: Language;
  children: ReactNode;
}) {
  const value: I18nValue = {
    language,
    t: (key, vars) => translate(language, key, vars),
  };
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export function useI18n(): I18nValue {
  return useContext(I18nContext);
}
