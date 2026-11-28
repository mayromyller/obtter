export type NetworkState = 'pending' | 'completed' | 'failed' | 'interrupted'

export interface NetworkSummary {
  seq: number
  deviceId: string
  method: string
  url: string
  state: NetworkState
  status: number | null
  failure: FailureReason | null
  duration: number | null
  startedAt: number
}

export type FailureReason = 'network' | 'timeout' | 'abort'

export interface FormField {
  name: string
  value?: string
  fileName?: string
  contentType?: string
}

export type Body =
  | { kind: 'text'; text: string; size: number; truncated: boolean }
  | { kind: 'form'; fields: FormField[]; truncated: boolean }
  | { kind: 'binary'; contentType?: string; size?: number }
  | { kind: 'unreadable'; reason: string }

export interface NetworkDetail extends NetworkSummary {
  requestId: string
  endedAt: number | null
  requestHeaders: [string, string][]
  requestBody: Body | null
  responseHeaders: [string, string][]
  responseBody: Body | null
}
