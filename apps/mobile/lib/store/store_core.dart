import 'package:flutter/material.dart';

/// O que as ações da store usam: gravar, reler o quadro e guardar o erro que a tela mostra.
abstract class StoreCore extends ChangeNotifier {
  String? error;

  Future<void> reload();

  /// Executa uma ação, mostra o erro (se houver) e relê o board.
  Future<bool> run(Future<void> Function() action) async {
    try {
      await action();
      error = null;
      await reload();
      return true;
    } catch (e) {
      error = '$e';
      notifyListeners();
      return false;
    }
  }
}
