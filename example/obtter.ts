// Importado antes de tudo, para capturar também as primeiras requisições.
import Obtter from 'obtter-react-native';

export const connectObtter = () => Obtter.connect({ appName: 'Obtter Example' });
export const disconnectObtter = () => Obtter.disconnect();

connectObtter();
