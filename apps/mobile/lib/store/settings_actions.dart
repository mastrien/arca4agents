import '../src/rust/api/arca.dart' as arca;
import 'store_core.dart';

/// Ordem das tarefas, carrinho e revisão, iguais no PC.
mixin SettingsActions on StoreCore {
  Future<bool> setReviewWeeks(int weeks) => run(() => arca.setReviewWeeks(weeks: weeks));
  Future<bool> setCartLimit(int? limit) => run(() => arca.setCartLimit(limit: limit));
  Future<bool> setCartLifetime(int? days) => run(() => arca.setCartLifetime(days: days));

  /// Ao ligar, devolve o aviso de quantas tarefas já passaram do prazo.
  Future<String?> setCartAutoReturn(bool enabled) async {
    String? notice;
    await run(() async => notice = await arca.setCartAutoReturn(enabled: enabled));
    return notice;
  }

  Future<bool> setTaskSort(String sort) => run(() => arca.setTaskSort(sort: sort));
}
