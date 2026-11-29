// Cada cenário devolve o que o app recebeu, para comparar com e sem o SDK.
import axios from 'axios';

const API = 'http://localhost:3333';
const PIXEL =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';

const read = async (response: Response) => {
  const text = await response.text();
  return `${response.status} ${text.length} ${text.slice(0, 60)}`;
};

const withAxios = async (run: () => Promise<{ status: number; data: any }>) => {
  const { status, data } = await run();
  const text = typeof data === 'string' ? data : JSON.stringify(data);
  return `${status} ${text.length} ${text.slice(0, 60)}`;
};

export const scenarios: [string, () => Promise<string>][] = [
  ['fetch GET', async () => read(await fetch(`${API}/json`))],
  [
    'fetch POST',
    async () =>
      read(
        await fetch(`${API}/echo`, {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', Authorization: 'Bearer exemplo' },
          body: JSON.stringify({ nome: "D'Ávila" }),
        }),
      ),
  ],
  ['axios GET', () => withAxios(() => axios.get(`${API}/json`))],
  ['axios POST', () => withAxios(() => axios.post(`${API}/echo`, { via: 'axios' }))],
  ['404', async () => read(await fetch(`${API}/status/404`))],
  ['500', async () => read(await fetch(`${API}/status/500`))],
  ['falha de rede', async () => read(await fetch('http://localhost:1/'))],
  ['timeout', () => withAxios(() => axios.get(`${API}/slow`, { timeout: 1000 }))],
  [
    'eventos do timeout',
    () =>
      new Promise(resolve => {
        const xhr = new XMLHttpRequest();
        const seen: string[] = [];
        for (const name of ['error', 'timeout', 'abort', 'load'] as const) {
          xhr.addEventListener(name, () => seen.push(name));
        }
        xhr.addEventListener('loadend', () => resolve(`${seen.join(',')} status ${xhr.status}`));
        xhr.open('GET', `${API}/slow?xhr`);
        xhr.timeout = 1000;
        xhr.send();
      }),
  ],
  [
    'cancelamento',
    async () => {
      const controller = new AbortController();
      setTimeout(() => controller.abort(), 300);
      return read(await fetch(`${API}/slow?abort`, { signal: controller.signal }));
    },
  ],
  [
    'FormData',
    async () => {
      const form = new FormData();
      form.append('legenda', 'perfil');
      form.append('foto', { uri: PIXEL, name: 'eu.png', type: 'image/png' } as any);
      return read(await fetch(`${API}/echo?form`, { method: 'POST', body: form }));
    },
  ],
  [
    'imagem',
    async () => {
      const response = await fetch(`${API}/image`);
      return `${response.status} ${(await response.blob()).size} bytes`;
    },
  ],
  [
    'arraybuffer',
    async () => {
      const { status, data } = await axios.get(`${API}/image?ab`, { responseType: 'arraybuffer' });
      return `${status} ${data.byteLength} bytes`;
    },
  ],
  ['resposta grande', async () => read(await fetch(`${API}/big`))],
];

export const burst = async () => {
  const started = Date.now();
  const responses = await Promise.all(
    Array.from({ length: 300 }, (_, i) => fetch(`${API}/json?i=${i}`).then(r => r.text())),
  );
  return `${responses.length} respostas em ${Date.now() - started} ms`;
};
