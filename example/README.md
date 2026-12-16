# App de exemplo

App React Native mínimo para validar o SDK. Os botões rodam cenários contra uma API local. "Logs nativos", "Rajada de logs" e "Crash nativo" escrevem logs pelo código nativo do exemplo (`ExampleLogsModule.kt`), para validar a aba Native Logs.

```bash
# na raiz do repositório: gera o pacote do SDK
pnpm install && pnpm --dir packages/sdk-react-native pack

cd example
npm install
npm run server      # API local na porta 3333
npm start           # Metro
adb reverse tcp:8081 tcp:8081
adb reverse tcp:8552 tcp:8552
adb reverse tcp:3333 tcp:3333
npm run android
```

Depois de mudar o SDK: gere o pacote de novo, `npm install ../packages/sdk-react-native/obtter-react-native-0.3.0.tgz` e `npm start -- --reset-cache`.
