import React, { useState } from 'react';
import { FlatList, Pressable, ScrollView, StyleSheet, Text, View } from 'react-native';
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

  const toggle = () => {
    if (sdk) disconnectObtter();
    else connectObtter();
    setSdk(!sdk);
  };

  const button = (label: string, onPress: () => void) => (
    <Pressable style={styles.button} onPress={onPress}>
      <Text style={styles.label}>{label}</Text>
    </Pressable>
  );

  return (
    <View style={styles.screen}>
      {button('Rodar cenarios', runAll)}
      {button('Rajada', () => run('rajada', burst))}
      {button(sdk ? 'Desligar SDK' : 'Ligar SDK', toggle)}
      {button('Travar JS 5 s', freeze)}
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
  label: { color: '#fff', textAlign: 'center' },
  line: { color: '#111', fontSize: 11 },
  row: { flexDirection: 'row', flexWrap: 'wrap', paddingVertical: 6, borderBottomWidth: 1, borderColor: '#ddd' },
  cell: { width: '16%', color: '#333', fontSize: 12 },
});

export default App;
