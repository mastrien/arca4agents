import 'dart:convert';

import '../models.dart';
import '../src/rust/api/arca.dart' as arca;
import 'store_core.dart';

/// Decisões. Ler e responder lançam o erro, porque a tela da decisão o mostra.
mixin DecisionActions on StoreCore {
  Future<List<DecisionSummaryView>> listDecisions({String? project, bool includeAll = false}) async {
    final raw = await arca.decisions(project: project, includeAll: includeAll);
    return (jsonDecode(raw) as List).map((e) => DecisionSummaryView.fromJson(e as Map<String, dynamic>)).toList();
  }

  Future<DecisionView> getDecision(int id) async {
    final raw = await arca.decision(id: id);
    return DecisionView.fromJson(jsonDecode(raw) as Map<String, dynamic>);
  }

  Future<DecisionView> resolveDecision(
    int id, {
    List<String> selectedOptions = const [],
    bool? approved,
    String? notes,
  }) async {
    final raw = await arca.resolveDecision(
      id: id,
      input: jsonEncode({
        'selected_options': selectedOptions,
        'approved': ?approved,
        'notes': ?notes,
      }),
    );
    final updated = DecisionView.fromJson(jsonDecode(raw) as Map<String, dynamic>);
    await reload();
    return updated;
  }

  Future<DecisionView> reopenDecision(int id) async {
    final raw = await arca.reopenDecision(id: id);
    final updated = DecisionView.fromJson(jsonDecode(raw) as Map<String, dynamic>);
    await reload();
    return updated;
  }

  Future<bool> deleteDecision(int id) => run(() => arca.deleteDecision(id: id));
}
