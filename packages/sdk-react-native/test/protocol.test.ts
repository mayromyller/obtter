import { describe, expect, it } from 'vitest'
import type { Message } from '../src/protocol'
import dropped from '../../../protocol/fixtures/dropped.json'
import error from '../../../protocol/fixtures/network-error.json'
import form from '../../../protocol/fixtures/network-request-form.json'
import request from '../../../protocol/fixtures/network-request.json'
import binary from '../../../protocol/fixtures/network-response-binary.json'
import response from '../../../protocol/fixtures/network-response.json'
import hello from '../../../protocol/fixtures/hello.json'
import sample from '../../../protocol/fixtures/performance-sample.json'
import jsOnly from '../../../protocol/fixtures/performance-sample-js-only.json'
import logs from '../../../protocol/fixtures/native-logs.json'
import logsStatus from '../../../protocol/fixtures/native-logs-status.json'
import logsUnavailable from '../../../protocol/fixtures/native-logs-status-unavailable.json'

const url = 'https://api.exemplo.com/usuarios'
const json = (text: string) => ({ kind: 'text', text, size: text.length, truncated: false }) as const

// `satisfies` confere cada exemplo contra os tipos; `toEqual`, contra o arquivo.
const expected: [unknown, Message][] = [
  [hello, {
    type: 'hello', protocol: 1, sdk: { name: 'react-native', version: '0.1.0' },
    device: { id: 'k3f9a1', name: 'Pixel 7', platform: 'android', osVersion: '34' },
    app: { name: 'Minha Loja' },
  } satisfies Message],
  [request, {
    type: 'network.request', id: 'k3f9a1-17', time: 1764300000000, method: 'POST', url,
    headers: [['content-type', 'application/json']], body: json('{"nome":"Ana"}'),
  } satisfies Message],
  [form, {
    type: 'network.request', id: 'k3f9a1-19', time: 1764300006000, method: 'POST', url: `${url}/foto`,
    headers: [['content-type', 'multipart/form-data']],
    body: {
      kind: 'form', truncated: false,
      fields: [{ name: 'legenda', value: 'perfil' }, { name: 'foto', fileName: 'eu.png', contentType: 'image/png' }],
    },
  } satisfies Message],
  [response, {
    type: 'network.response', id: 'k3f9a1-17', time: 1764300000230, duration: 230, method: 'POST', url,
    status: 201, headers: [['content-type', 'application/json']], body: json('{"id":1}'),
  } satisfies Message],
  [binary, {
    type: 'network.response', id: 'k3f9a1-20', time: 1764300007000, duration: 80, method: 'GET', url: `${url}/1/foto`,
    status: 200, headers: [['content-type', 'image/png']],
    body: { kind: 'binary', contentType: 'image/png', size: 5120 },
  } satisfies Message],
  [error, {
    type: 'network.error', id: 'k3f9a1-18', time: 1764300005000, duration: 5000, method: 'GET', url,
    reason: 'timeout',
  } satisfies Message],
  [sample, {
    type: 'performance.sample', time: 1764300001000, interval: 1000,
    jsFps: 59.6, uiFps: 60, refreshRate: 60, memory: 187654144, cpu: 23.5,
  } satisfies Message],
  [jsOnly, { type: 'performance.sample', time: 1764300006200, interval: 5200, jsFps: 0.4 } satisfies Message],
  [dropped, { type: 'dropped', count: 12 } satisfies Message],
  [logs, {
    type: 'native.logs', dropped: 3,
    entries: [
      { time: 1764300000123.456, level: 'info', tag: 'ReactNativeJS', pid: 4242, tid: 4280, message: 'Running "MinhaLoja"' },
      {
        time: 1764300001500.25, level: 'error', tag: 'ReactNative', pid: 4242, tid: 4242,
        message: 'Failed to load image\njava.io.IOException: HTTP 404\n\tat com.minhaloja.ImageLoader.fetch(ImageLoader.java:112)',
      },
      {
        time: 1764299000000, level: 'fatal', tag: 'AndroidRuntime', pid: 4100, tid: 4100,
        message: 'FATAL EXCEPTION: main\nProcess: com.minhaloja, PID: 4100\njava.lang.IllegalStateException: boom', previousRun: true,
      },
    ],
  } satisfies Message],
  [logsStatus, { type: 'native.logs.status', capturing: true } satisfies Message],
  [logsUnavailable, { type: 'native.logs.status', capturing: false, reason: 'Precisa do Android 7.0 ou mais novo.' } satisfies Message],
]

describe('protocolo', () => {
  it.each(expected)('o exemplo confere com os tipos (%#)', (fixture, message) => {
    expect(fixture).toEqual(message)
  })
})
