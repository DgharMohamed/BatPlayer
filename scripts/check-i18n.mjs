#!/usr/bin/env node
/**
 * i18n key check — run with `npm run check:i18n`.
 *
 * Two kinds of drift fail the run:
 *   1. dictionary drift — a key exists in one locale file and not another;
 *   2. code drift — `t("some.key")` in `src/` names a key English does not
 *      define, which renders the raw key in the UI.
 *
 * English keys that nothing references are warnings, not failures. A key can
 * be reached through a template literal (`t(`osd.loop_${mode}`)`) or handed to
 * `t()` from a data table, so the scan accepts template-literal prefixes and
 * any dotted string literal as a reference; a leftover row is still worth a
 * look because it usually means a surface stopped using a translated string.
 */
import { readFileSync, readdirSync, statSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const i18nDir = path.join(root, "src", "i18n");
const sourceRoot = path.join(root, "src");

/** Dotted paths of every string leaf, in file order. */
function flatten(value, prefix = "", into = new Map()) {
  for (const [key, child] of Object.entries(value)) {
    const dotted = prefix === "" ? key : `${prefix}.${key}`;
    if (typeof child === "string") {
      into.set(dotted, child);
    } else if (child !== null && typeof child === "object") {
      flatten(child, dotted, into);
    } else {
      throw new Error(`${dotted} is neither a string nor an object`);
    }
  }
  return into;
}

const dictionaryFiles = readdirSync(i18nDir)
  .filter((name) => name.endsWith(".json"))
  .sort();

const dictionaries = new Map(
  dictionaryFiles.map((name) => [
    name,
    flatten(JSON.parse(readFileSync(path.join(i18nDir, name), "utf8"))),
  ]),
);

const english = dictionaries.get("en.json");
if (english === undefined) {
  console.error("check-i18n: src/i18n/en.json is missing — it is the reference dictionary");
  process.exit(1);
}

/** Every file under src/ that may contain a translation call. */
function sourceFiles(dir) {
  const found = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      found.push(...sourceFiles(full));
    } else if (/\.(ts|svelte)$/.test(entry.name) && !entry.name.endsWith(".json")) {
      found.push(full);
    }
  }
  return found;
}

const staticCalls = new Set();
const dynamicPrefixes = new Set();
const dottedLiterals = new Set();
/** Leaf names appearing as literals in a file that calls t() with a variable. */
const dynamicLeaves = new Set();

for (const file of sourceFiles(sourceRoot)) {
  const text = readFileSync(file, "utf8");
  // t("key") / t('key') — the exact keys the UI asks for.
  for (const match of text.matchAll(/\bt\(\s*["']([^"']+)["']\s*\)/g)) {
    staticCalls.add(match[1]);
  }
  // t(`osd.loop_${mode}`) — a prefix covering a family of keys.
  for (const match of text.matchAll(/\bt\(\s*`([^`$]*)\$\{/g)) {
    dynamicPrefixes.add(match[1]);
  }
  // Any dotted string literal: keys handed to t() from a table, and the keys
  // of file names that merely look like keys (harmless, see the header).
  for (const match of text.matchAll(/["'`]([a-z][a-zA-Z0-9_]*(?:\.[a-z][a-zA-Z0-9_]*)+)["'`]/g)) {
    dottedLiterals.add(match[1]);
  }
  // t($osd.kind) names no key statically, so the union members it can hold
  // are collected instead: the leaf names this file compares or passes
  // around. Without this, `osd.paused`/`osd.playing` read as dead keys.
  if (/\bt\(\s*[^"'`\s)]/.test(text)) {
    for (const match of text.matchAll(/["'`]([a-z][a-zA-Z0-9_]{2,})["'`]/g)) {
      dynamicLeaves.add(match[1]);
    }
  }
}

const failures = [];
const warnings = [];

// 1. Dictionary drift, each locale against English (the reference tree).
for (const [name, keys] of dictionaries) {
  if (name === "en.json") continue;
  const missing = [...english.keys()].filter((key) => !keys.has(key));
  const extra = [...keys.keys()].filter((key) => !english.has(key));
  if (missing.length > 0) {
    failures.push(`${name}: ${missing.length} key(s) English has and this file lacks:\n  ${missing.join("\n  ")}`);
  }
  if (extra.length > 0) {
    failures.push(`${name}: ${extra.length} key(s) not in English:\n  ${extra.join("\n  ")}`);
  }
}

// 2. Code drift: a literal t() call whose key no dictionary defines.
const known = new Set(english.keys());
const unknownCalls = [...staticCalls].filter((key) => !known.has(key)).sort();
if (unknownCalls.length > 0) {
  failures.push(`t() calls with no English key:\n  ${unknownCalls.join("\n  ")}`);
}

// Warnings: English keys no call site or literal mentions.
const unused = [...known]
  .filter((key) => {
    if (staticCalls.has(key) || dottedLiterals.has(key)) return false;
    if (dynamicLeaves.has(key.slice(key.lastIndexOf(".") + 1))) return false;
    for (const prefix of dynamicPrefixes) {
      if (key.startsWith(prefix)) return false;
    }
    return true;
  })
  .sort();

if (unused.length > 0) {
  warnings.push(`${unused.length} English key(s) referenced nowhere in src/:\n  ${unused.join("\n  ")}`);
}

const summary = [...dictionaries]
  .map(([name, keys]) => `${name} ${keys.size}`)
  .join(", ");
console.log(`check-i18n: ${summary} (${staticCalls.size} literal t() calls)`);

for (const warning of warnings) {
  console.warn(`\nwarning: ${warning}`);
}

if (failures.length > 0) {
  for (const failure of failures) {
    console.error(`\nerror: ${failure}`);
  }
  console.error(`\ncheck-i18n: FAILED (${failures.length} problem(s))`);
  process.exit(1);
}

console.log("check-i18n: OK");
