// Autolinking: o módulo nativo existe só no Android. No iOS o SDK envia apenas JS FPS.
// `.cjs` porque o pacote é ESM; versões antigas da CLI acham o pacote sozinhas.
module.exports = {
  dependency: {
    platforms: {
      android: {
        sourceDir: './android',
        packageImportPath: 'import com.obtter.reactnative.ObtterPackage;',
        packageInstance: 'new ObtterPackage()',
      },
      ios: null,
    },
  },
}
