# obtter-react-native

[English](README.md) · **Português (Brasil)**

Envia o tráfego de rede, as métricas de desempenho (FPS, memória e CPU) e os logs nativos de um app React Native para o inspetor desktop obtter.

Fora de `__DEV__`, `connect()` não faz nada.

## Instalar

O pacote ainda não está no npm. Gere o arquivo no repositório do obtter e instale no seu app:

```bash
# no repositório do obtter
pnpm --dir packages/sdk-react-native pack
# no seu app
npm install /caminho/para/obtter-react-native-0.3.0.tgz
```

No Android, o pacote traz um módulo nativo em Kotlin, ligado pelo autolinking. **Recompile o app** depois de instalar (`npx react-native run-android`); só recarregar o JavaScript não basta. No iOS não há código nativo.

## Usar

No início do arquivo de entrada (`index.js`), antes de importar o app:

```ts
import Obtter from 'obtter-react-native'

if (__DEV__) {
  Obtter.connect({ appName: 'Minha Loja' })
}
```

| Opção | Padrão | Para quê |
|---|---|---|
| `appName` | obrigatório | Identificar o app no desktop |
| `host` | `'localhost'` | IP do computador, no caso de Wi-Fi |
| `port` | `8552` | Porta do desktop |
| `ignoreUrls` | `[]` | Trechos ou expressões de URLs a não capturar |
| `redactHeaders` | `[]` | Headers enviados como `***` |
| `maxBodyBytes` | 2 MB | Limite por body |
| `performance` | `true` | Coletar FPS, memória e CPU |
| `nativeLogs` | `true` | Enviar os logs nativos do app (Android) |

`Obtter.disconnect()` encerra a conexão e desfaz a instrumentação.

No Android, emulador ou USB: `adb reverse tcp:8552 tcp:8552`.

## O que é capturado

Tudo o que passa pelo `XMLHttpRequest`: o `fetch` do React Native, o axios e bibliotecas baseadas neles.

Não são capturados: bibliotecas de rede nativas, imagens carregadas por componentes nativos e requisições feitas antes do `connect()`.

De binários e arquivos são enviados só tipo, nome e tamanho.

Headers como `Authorization` são enviados como estão, a menos que listados em `redactHeaders`.

## Métricas

Coletadas a cada segundo, só com o desktop conectado e o app em primeiro plano. Não entram na fila: o que acontece sem conexão não é enviado depois.

| Métrica | Android | iOS |
|---|---|---|
| UI FPS | Quadros da thread principal (`Choreographer`) | não medida |
| JS FPS | `requestAnimationFrame` na thread JS | igual |
| Memória | Residente do processo (RSS) | não medida |
| CPU | Tempo de CPU do processo; 100% = um núcleo, como no `top` | não medida |

As taxas usam o tempo realmente decorrido: depois de um travamento da thread JS, a amostra seguinte cobre o travamento inteiro, com JS FPS perto de zero.

Medir tem custo: o `requestAnimationFrame` acorda a thread JS a cada quadro, e o `Choreographer`, a thread principal. Para desligar, passe `performance: false`.

## Logs nativos

No Android 7.0 ou mais novo, com o desktop conectado, o SDK lê o logcat do próprio app (`logcat --pid`): módulos nativos, o próprio React Native e bibliotecas como o OkHttp. O `console.log` do JavaScript também aparece lá, com a tag `ReactNativeJS`; o desktop oculta essas linhas por padrão.

- Linhas escritas antes do `connect()`, ou com o desktop fora do ar, são recuperadas do buffer de logs do Android, enquanto ele ainda as guardar. Um reload não as envia de novo.
- Uma pilha (`Log.e(tag, mensagem, throwable)`) chega como uma entrada só, com a hora em que foi escrita.
- Depois de um crash nativo, o launch seguinte envia a pilha do crash, lida do buffer de crash do Android, uma vez só e marcada como execução anterior.
- O lado nativo guarda até 20.000 linhas enquanto a thread JS está ocupada ou o app está em segundo plano, e informa quantas precisou descartar. Os logs nunca entram na fila dos eventos de rede.
- Não são capturados: outros processos (por exemplo o `ActivityManager`) e o iOS.

Capturar tem custo: um processo `logcat` roda enquanto o desktop está conectado. Para desligar, passe `nativeLogs: false`.
