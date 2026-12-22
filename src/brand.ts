import brandJson from "../brand.json";

export interface LegacyDataDirEntry {
  qualifier: string;
  organization: string;
  application: string;
}

export interface BrandConfig {
  appName: string;
  tagline: string;
  windowTitle: string;
  mascotName: string;
  mascotSpecies: string;
  aiHelperKey: string;
  mcpBinaryStem: string;
  mcpServerInfoName: string;
  dataDirQualifier: string;
  dataDirOrganization: string;
  dataDirApplication: string;
  legacyDataDirs: LegacyDataDirEntry[];
}

/**
 * Single source of truth for user-facing brand names in the UI.
 * Imported directly from root `brand.json` (shared with Rust `stash_core::brand`).
 */
export const BRAND: BrandConfig = brandJson;
