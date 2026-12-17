// SPDX-License-Identifier: AGPL-3.0-or-later
// spec-to-html.js <specification.md> <out.html>
// Turns the specification's Markdown into one HTML page for printing.
// Pictures and fonts are read from the Markdown file's own folder (wireframes/).
const fs = require('fs');
const path = require('path');
const md = require('markdown-it')({ html: false, linkify: false, typographer: false });
const [,, src, out] = process.argv;
const text = fs.readFileSync(src, 'utf8');
let html = md.render(text);
// an image and the italic line under it become one figure
html = html.replace(/<p><img src="([^"]+)" alt="([^"]*)"\s*\/?><\/p>\s*(?:<p><em>([\s\S]*?)<\/em><\/p>)?/g,
  (m, s, alt, cap) => `<figure class="board"><img src="${s}" alt="${alt}">${cap ? `<figcaption>${cap}</figcaption>` : ''}</figure>`);
// tables get a wrapper, so a table and its rules are kept or scaled as one block
html = html.replace(/<table>/g, '<div class="tw"><table>').replace(/<\/table>/g, '</table></div>');
// a paragraph that introduces what follows stays with it
html = html.replace(/<p>((?:(?!<\/p>)[\s\S])*?:)<\/p>(?=\s*<(?:ul|ol|div class="tw"|figure))/g, '<p class="intro">$1</p>');
// a run-in heading (a paragraph that is all bold) stays with what follows
html = html.replace(/<p>(<strong>[^<]*<\/strong>)<\/p>/g, '<p class="intro">$1</p>');
// a short paragraph directly above a figure stays with it
html = html.replace(/<p>((?:(?!<\/p>)[\s\S]){1,600})<\/p>(?=\s*<figure)/g, '<p class="intro">$1</p>');
// the line under the title
html = html.replace(/(<h1>[\s\S]*?<\/h1>\s*)<p>/, '$1<p class="meta">');
const css = fs.readFileSync(path.join(__dirname, 'spec.css'), 'utf8');
const title = (text.match(/^# (.+)$/m) || [, 'Specification'])[1];
const base = 'file://' + path.resolve(path.dirname(src)) + '/';
fs.writeFileSync(out, `<!doctype html><html lang="en-GB"><head><meta charset="utf-8"><base href="${base}"><title>${title}</title><style>${css}</style></head><body><main>${html}</main></body></html>`);
console.log('wrote', out, (html.match(/<figure/g) || []).length, 'figures', (html.match(/<table>/g) || []).length, 'tables');
