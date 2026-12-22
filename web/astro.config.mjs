// @ts-check
import { defineConfig } from 'astro/config';
import react from '@astrojs/react';

export default defineConfig({
  site: 'https://synth.pengopal.com',
  output: 'static',
  integrations: [react()],
  // Astro hashes the scripts and styles it emits and writes this policy into each page. `connect-src 'none'` is what
  // makes "your file never leaves this tab" a rule the browser enforces. public/_headers repeats it for workers.
  security: {
    csp: {
      directives: [
        "default-src 'none'",
        "connect-src 'none'",
        "worker-src 'self'",
        "img-src 'self' data:",
        "font-src 'self'",
        "object-src 'none'",
        "base-uri 'none'",
        "form-action 'none'",
      ],
    },
  },
});
