/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** "1" w wersji z Microsoft Store (scripts/build-windows-msix.ps1): bez własnego updatera. */
  readonly VITE_STORE?: string;
}
