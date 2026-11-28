// Declaração mínima do que o SDK usa, para compilar sem instalar o React Native.
declare module 'react-native' {
  export const NativeModules: Record<string, unknown>
  export const Platform: { OS: string; Version: string | number; constants: object }
  export const AppState: {
    currentState: string | null
    addEventListener(type: 'change', listener: (state: string) => void): { remove(): void }
  }
}
