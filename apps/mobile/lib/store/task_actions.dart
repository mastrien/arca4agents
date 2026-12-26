import 'dart:convert';

import '../models.dart';
import '../src/rust/api/arca.dart' as arca;
import 'store_core.dart';

/// Tarefas, bloqueios, revisão da estante e sugestões.
mixin TaskActions on StoreCore {
  /// Id da tarefa criada, ou nulo se falhou (o erro fica em [error]).
  Future<int?> addTask({
    required String title,
    String? due,
    String? project,
    bool daily = false,
    String status = 'CART',
    int? repeatEveryDays,
    String? repeatAnchor,
    String? notes,
  }) async {
    int? id;
    await run(() async {
      id = (await arca.addTask(
        input: jsonEncode({
          'title': title,
          'due': due,
          'project': project,
          'daily': daily,
          'status': status,
          'repeat_every_days': ?repeatEveryDays,
          if (repeatAnchor != null && repeatAnchor.isNotEmpty) 'repeat_anchor': repeatAnchor,
          'notes': ?notes,
        }),
      ))
          .toInt();
    });
    return id;
  }

  /// Aviso a mostrar depois que a tarefa [id] entrou no carrinho; nulo se está dentro do limite.
  Future<CartOverflow?> cartOverflow(int id) async {
    try {
      final json = jsonDecode(await arca.cartOverflow(id: id));
      return json == null ? null : CartOverflow.fromJson(json);
    } catch (_) {
      return null; // é só um aviso: a tarefa já entrou no carrinho
    }
  }

  Future<bool> editTask(
    int id, {
    String? title,
    String? due,
    String? project,
    bool? daily,
    int? repeatEveryDays,
    String? repeatAnchor,
    String? notes,
    List<int> addBlockers = const [],
    List<int> removeBlockers = const [],
  }) =>
      run(() => arca.editTask(
            id: id,
            changes: jsonEncode({
              'title': title,
              'due': due ?? '',
              'project': project ?? '',
              'daily': daily,
              'repeat_every_days': ?repeatEveryDays,
              if (repeatAnchor != null && repeatAnchor.isNotEmpty) 'repeat_anchor': repeatAnchor,
              'notes': ?notes,
              'add_blockers': addBlockers,
              'remove_blockers': removeBlockers,
            }),
          ));

  /// Tarefas que podem bloquear `id`.
  Future<List<Blocker>> blockerOptions(int id) async =>
      [for (final b in jsonDecode(await arca.blockerOptions(id: id)) as List) Blocker.fromJson(b)];

  Future<bool> moveTask(int id, String status) => run(() => arca.moveTask(id: id, status: status));
  /// Desfaz um [moveTask]: a tarefa volta com a data de entrada no carrinho que tinha antes.
  Future<bool> restoreTask(TaskView before) =>
      run(() => arca.restoreTask(id: before.id, status: before.status, cartedAt: before.cartedAt));
  Future<bool> keepTask(int id) => run(() => arca.keepTask(id: id));
  Future<bool> keepOnShelf(int id) => run(() => arca.keepOnShelf(id: id));
  /// Começa a revisão da estante, ou nulo se falhou (o erro fica em [error]).
  Future<List<ReviewItem>?> startReview() async {
    List<ReviewItem>? items;
    await run(() async => items = (jsonDecode(await arca.startReview()) as List).map((e) => ReviewItem.fromJson(e)).toList());
    return items;
  }

  Future<bool> deleteTask(int id) => run(() => arca.deleteTask(id: id));

  Future<bool> approve(int id) => run(() => arca.approveSuggestion(id: id));
  /// [reason]: motivo opcional, que o agente lê em `list_suggestions`.
  Future<bool> reject(int id, {String? reason}) {
    final r = reason?.trim();
    return run(() => arca.rejectSuggestion(id: id, reason: r == null || r.isEmpty ? null : r));
  }
}
