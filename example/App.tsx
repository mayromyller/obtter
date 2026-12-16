import React, { useState } from 'react';
import { FlatList, NativeModules, Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
import { connectObtter, disconnectObtter } from './obtter';
import { burst, scenarios } from './scenarios';

function App() {
  const [sdk, setSdk] = useState(true);
  const [lines, setLines] = useState<string[]>([]);
  const [list, setList] = useState(false);

  const log = (line: string) => {
    console.log(`RESULT ${line}`);
    setLines(current => [...current, line]);
  };

  const run = async (name: string, scenario: () => Promise<string>) => {
    try {
      log(`${name}: ${await scenario()}`);
    } catch (error: any) {
      log(`${name}: ERRO ${error.name} ${error.message}`);
    }
  };

  const runAll = async () => {
    setLines([]);
    log(`SDK ${sdk ? 'ligado' : 'desligado'}`);
    for (const [name, scenario] of scenarios) {
      await run(name, scenario);
    }
    log('FIM');
  };

  // Ocupa a thread JS, para ver o JS FPS cair na amostra seguinte.
  const freeze = () => {
    log('travando a thread JS por 5 s');
    setTimeout(() => {
      const end = Date.now() + 5000;
      while (Date.now() < end) {}
      log('thread JS livre');
    }, 50);
  };

  // Logs escritos pelo código nativo, para validar a aba Native Logs.
  const nativeLogs = () => {
    NativeModules.ExampleLogs.sample();
    log('logs nativos escritos');
  };

  const logBurst = () => {
    NativeModules.ExampleLogs.burst(2000);
    log('2000 linhas de log escritas');
  };

  const toggle = () => {
    if (sdk) disconnectObtter();
    else connectObtter();
    setSdk(!sdk);
  };

  const button = (label: string, onPress: () => void, grow = false) => (
    <Pressable style={[styles.button, grow && styles.grow]} onPress={onPress}>
      <Text style={styles.label}>{label}</Text>
    </Pressable>
  );

  return (
    <View style={styles.screen}>
      {button('Rodar cenarios', runAll)}
      {button('Rajada', () => run('rajada', burst))}
      {button(sdk ? 'Desligar SDK' : 'Ligar SDK', toggle)}
      {button('Travar JS 5 s', freeze)}
      <View style={styles.pair}>
        {button('Logs nativos', nativeLogs, true)}
        {button('Rajada de logs', logBurst, true)}
        {button('Crash nativo', () => NativeModules.ExampleLogs.crash(), true)}
      </View>
      {button(list ? 'Ver resultados' : 'Lista longa', () => setList(!list))}
      {list ? (
        <FlatList
          testID="lista"
          data={ROWS}
          keyExtractor={row => String(row)}
          renderItem={({ item }) => (
            <View style={styles.row}>
              {Array.from({ length: 12 }, (_, i) => (
                <Text key={i} style={styles.cell}>
                  {(item * 31 + i * 7) % 1000}
                </Text>
              ))}
            </View>
          )}
        />
      ) : (
        <ScrollView>
          {lines.map((line, i) => (
            <Text key={i} style={styles.line}>
              {line}
            </Text>
          ))}
        </ScrollView>
      )}
    </View>
  );
}

const ROWS = Array.from({ length: 3000 }, (_, i) => i);

const styles = StyleSheet.create({
  screen: { flex: 1, paddingTop: 48, paddingHorizontal: 16, backgroundColor: '#fff' },
  button: { backgroundColor: '#1d4ed8', padding: 12, marginBottom: 8, borderRadius: 6 },
  grow: { flex: 1 },
  pair: { flexDirection: 'row', gap: 8 },
  label: { color: '#fff', textAlign: 'center' },
  line: { color: '#111', fontSize: 11 },
  row: { flexDirection: 'row', flexWrap: 'wrap', paddingVertical: 6, borderBottomWidth: 1, borderColor: '#ddd' },
  cell: { width: '16%', color: '#333', fontSize: 12 },
});

export default App;
