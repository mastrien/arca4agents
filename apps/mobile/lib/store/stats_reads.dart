import 'dart:convert';

import '../models.dart';
import '../src/rust/api/arca.dart' as arca;
import 'store_core.dart';

/// Leituras da tela de gráficos e do histórico.
mixin StatsReads on StoreCore {
  Future<List<HistoryView>> history() async =>
      (jsonDecode(await arca.history()) as List).map((e) => HistoryView.fromJson(e)).toList();

  Future<List<StatusSnapshot>> statusSnapshots() async =>
      (jsonDecode(await arca.statusSnapshots()) as List).map((e) => StatusSnapshot.fromJson(e)).toList();

  Future<AgentTime> agentTime() async => AgentTime.fromJson(jsonDecode(await arca.agentTime()));

  /// Cotas que os gráficos deste aparelho não mostram (agente ou `agente|janela`).
  Future<List<String>> usageHidden() async => List<String>.from(jsonDecode(await arca.usageHidden()));
  Future<List<String>> setUsageHidden(List<String> keys) async =>
      List<String>.from(jsonDecode(await arca.setUsageHidden(keys: jsonEncode(keys))));

  Future<List<UsageSample>> usageSamples(int days) async =>
      (jsonDecode(await arca.usageSamples(days: days)) as List).map((e) => UsageSample.fromJson(e)).toList();
}
