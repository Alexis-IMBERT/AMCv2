import { FluentBundle, FluentResource, type FluentVariable } from "@fluent/bundle";
import en from "../locales/en.ftl?raw";
import fr from "../locales/fr.ftl?raw";
import { store, stored } from "./storage";

export const languages = { en: "English", fr: "Français" } as const;
export type Language = keyof typeof languages;

const bundles = { en: bundle("en", en), fr: bundle("fr", fr) };

function bundle(language: string, text: string): FluentBundle {
  const bundle = new FluentBundle(language, { useIsolating: false });
  bundle.addResource(new FluentResource(text));
  return bundle;
}

function initial(): Language {
  const chosen = stored("language") ?? navigator.language;
  return chosen.startsWith("fr") ? "fr" : "en";
}

const state = $state({ language: initial() });

export const language = () => state.language;

export function setLanguage(language: Language) {
  state.language = language;
  store("language", language);
  document.documentElement.lang = language;
}

/** Text in the chosen language, or in English if it is not translated. */
export function t(id: string, values?: Record<string, FluentVariable>): string {
  for (const bundle of [bundles[state.language], bundles.en]) {
    const message = bundle.getMessage(id);
    if (message?.value) return bundle.formatPattern(message.value, values);
  }
  return id;
}

export const number = (value: number, digits = 2) =>
  value.toLocaleString(state.language, { maximumFractionDigits: digits });
