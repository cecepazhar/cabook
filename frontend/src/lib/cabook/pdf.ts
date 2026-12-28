// PDF.js fed through IPC: it asks for byte ranges, so a large file is never loaded whole.
// Nothing in a PDF is run: there is no annotation layer and no scripting sandbox here.

import { invoke_cabookPdfChunk } from '$lib/api/generated_bindings';
import * as pdfjs from 'pdfjs-dist';
import workerUrl from 'pdfjs-dist/build/pdf.worker.min.mjs?url';

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

const CHUNK = 262_144;

const chunk = async (id: string, offset: number, length: number): Promise<Uint8Array> =>
  new Uint8Array(await invoke_cabookPdfChunk(id, offset, length));

export function openPdf(id: string, size: number, onError: (e: unknown) => void) {
  class Transport extends pdfjs.PDFDataRangeTransport {
    override requestDataRange(begin: number, end: number) {
      chunk(id, begin, end - begin).then((bytes) => this.onDataRange(begin, bytes), onError);
    }
  }
  return pdfjs.getDocument({
    range: new Transport(size, null),
    rangeChunkSize: CHUNK,
    disableAutoFetch: true,
    disableStream: true,
    cMapUrl: '/pdfjs/cmaps/',
    cMapPacked: true,
    standardFontDataUrl: '/pdfjs/standard_fonts/',
    wasmUrl: '/pdfjs/wasm/',
    // The app's CSP allows no eval and no WebAssembly; PDF.js has plain fallbacks.
    useWasm: false,
    enableXfa: false
  });
}

export { pdfjs };
