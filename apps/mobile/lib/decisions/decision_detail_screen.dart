import 'package:flutter/material.dart';

import '../models.dart';
import '../store.dart';
import '../theme.dart';
import '../ui/common.dart';
import 'badges.dart';
import 'image_attachment.dart';
import 'mermaid_diagram.dart';

/// Tela de detalhes e resposta para uma decisão (alternativas, aprovação, anexos e histórico ADR).
class DecisionDetailScreen extends StatefulWidget {
  final ArcaStore store;
  final int decisionId;

  const DecisionDetailScreen({super.key, required this.store, required this.decisionId});

  @override
  State<DecisionDetailScreen> createState() => _DecisionDetailScreenState();
}

class _DecisionDetailScreenState extends State<DecisionDetailScreen> {
  DecisionView? _detail;
  bool _loading = true;
  bool _saving = false;
  bool _editing = false;
  String? _error;
  final List<String> _selected = [];
  final TextEditingController _notesController = TextEditingController();

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void didUpdateWidget(covariant DecisionDetailScreen oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.decisionId != widget.decisionId) {
      _load();
    }
  }

  @override
  void dispose() {
    _notesController.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    setState(() {
      _loading = true;
      _error = null;
    });
    try {
      final d = await widget.store.getDecision(widget.decisionId);
      if (!mounted) return;
      setState(() {
        _detail = d;
        _selected
          ..clear()
          ..addAll(d.selectedOptions);
        _notesController.text = d.notes ?? '';
        _editing = false;
        _loading = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _loading = false;
      });
    }
  }

  void _toggleOption(DecisionOption opt, bool allowMultiple) {
    setState(() {
      if (allowMultiple) {
        if (_selected.contains(opt.id)) {
          _selected.remove(opt.id);
        } else {
          _selected.add(opt.id);
        }
      } else {
        if (_selected.contains(opt.id)) {
          _selected.clear();
        } else {
          _selected
            ..clear()
            ..add(opt.id);
        }
      }
    });
  }

  Future<void> _resolve({bool? approved}) async {
    final d = _detail;
    if (d == null) return;
    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      final notes = _notesController.text.trim();
      final updated = await widget.store.resolveDecision(
        d.id,
        selectedOptions: d.kind == 'ALTERNATIVES' ? List<String>.from(_selected) : const [],
        approved: d.kind == 'APPROVAL' ? approved : null,
        notes: notes.isEmpty ? null : notes,
      );
      if (!mounted) return;
      setState(() {
        _detail = updated;
        _selected
          ..clear()
          ..addAll(updated.selectedOptions);
        _notesController.text = updated.notes ?? '';
        _editing = false;
        _saving = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _saving = false;
      });
    }
  }

  Future<void> _reopen() async {
    final d = _detail;
    if (d == null) return;
    setState(() {
      _saving = true;
      _error = null;
    });
    try {
      final updated = await widget.store.reopenDecision(d.id);
      if (!mounted) return;
      setState(() {
        _detail = updated;
        _selected.clear();
        _notesController.clear();
        _editing = false;
        _saving = false;
      });
    } catch (e) {
      if (!mounted) return;
      setState(() {
        _error = '$e';
        _saving = false;
      });
    }
  }

  String _optionLabel(DecisionView d, String optId) {
    for (final o in d.options) {
      if (o.id == optId) return o.label;
    }
    return optId;
  }

  Future<void> _confirmDelete() async {
    final d = _detail;
    if (d == null) return;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Excluir decisão?'),
        content: const Text('A decisão e seus anexos serão removidos deste aparelho e na próxima sincronização.'),
        actions: [
          TextButton(onPressed: () => Navigator.pop(ctx, false), child: const Text('Cancelar')),
          FilledButton(onPressed: () => Navigator.pop(ctx, true), child: const Text('Excluir')),
        ],
      ),
    );
    if (confirmed != true || !mounted) return;
    final ok = await widget.store.deleteDecision(d.id);
    if (ok && mounted) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final c = context.arca;
    final d = _detail;
    final showForm = d != null && (d.state == 'PENDING' || (d.state == 'DECIDED' && _editing));

    return Scaffold(
      appBar: AppBar(
        title: const Text('Decisão'),
        actions: [
          if (d != null)
            IconButton(
              tooltip: 'Excluir',
              icon: const Icon(Icons.delete_outline),
              onPressed: _saving ? null : _confirmDelete,
            ),
        ],
      ),
      body: _loading
          ? const Center(child: CircularProgressIndicator())
          : d == null
              ? Center(child: Text(_error ?? 'Decisão não encontrada.', style: TextStyle(color: c.muted)))
              : ListView(
                  padding: const EdgeInsets.fromLTRB(16, 8, 16, 32),
                  children: [
                    if (_error != null)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 12),
                        child: Panel(
                          color: c.attentionTint,
                          border: c.attentionTint,
                          child: Text(_error!, style: TextStyle(color: c.attention)),
                        ),
                      ),
                    Wrap(
                      spacing: 8,
                      runSpacing: 6,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        StateBadge(state: d.state),
                        KindBadge(
                          text: d.kind == 'APPROVAL'
                              ? 'Aprovar ou rejeitar'
                              : d.allowMultiple
                                  ? 'Múltipla escolha'
                                  : 'Escolha única',
                          color: c.text2,
                          background: c.recessed,
                        ),
                        if (d.project != null)
                          KindBadge(text: '@${d.project}', color: c.text2, background: c.recessed),
                      ],
                    ),
                    const SizedBox(height: 10),
                    Text(d.title, style: const TextStyle(fontSize: 20, fontWeight: FontWeight.w700)),
                    const SizedBox(height: 6),
                    Text(
                      'Aberta por ${d.agent ?? d.createdBy} · ${d.createdLabel}'
                      '${d.decidedLabel != null ? ' · respondida ${d.decidedLabel}' : ''}'
                      '${d.taskId != null ? ' · tarefa #${d.taskId}' : ''}',
                      style: TextStyle(fontSize: 12.5, color: c.muted),
                    ),
                    if (d.context != null && d.context!.isNotEmpty) ...[
                      const SizedBox(height: 16),
                      Panel(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text('CONTEXTO', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: c.muted)),
                            const SizedBox(height: 6),
                            Text(d.context!, style: TextStyle(fontSize: 14, color: c.text2, height: 1.45)),
                          ],
                        ),
                      ),
                    ],
                    if (d.attachments.isNotEmpty) ...[
                      const SizedBox(height: 16),
                      SectionTitle('Anexos · ${d.attachments.length}'),
                      for (final att in d.attachments) ...[
                        if (att.kind == 'MERMAID' && att.contentText != null)
                          MermaidDiagram(code: att.contentText!, label: att.label)
                        else if (att.kind == 'IMAGE')
                          DecisionImageAttachment(attachment: att),
                        const SizedBox(height: 10),
                      ],
                    ],
                    if (d.state == 'DECIDED' && !_editing) ...[
                      const SizedBox(height: 16),
                      Panel(
                        color: c.accentTint,
                        border: c.accentLine,
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            Text('DECISÃO REGISTRADA', style: TextStyle(fontSize: 11, fontWeight: FontWeight.w700, color: c.accent)),
                            const SizedBox(height: 8),
                            if (d.kind == 'APPROVAL')
                              Text(
                                d.approved == true ? 'Aprovada' : 'Rejeitada',
                                style: TextStyle(
                                  fontSize: 17,
                                  fontWeight: FontWeight.w700,
                                  color: d.approved == true ? c.ok : const Color(0xFFA3261F),
                                ),
                              )
                            else if (d.selectedOptions.isNotEmpty)
                              for (final optId in d.selectedOptions)
                                Padding(
                                  padding: const EdgeInsets.only(bottom: 4),
                                  child: Text(
                                    '• ${_optionLabel(d, optId)}',
                                    style: const TextStyle(fontSize: 15, fontWeight: FontWeight.w600),
                                  ),
                                )
                            else
                              Text('Resposta livre via anotações', style: TextStyle(fontSize: 15, fontWeight: FontWeight.w600, color: c.accent)),
                            if (d.notes != null && d.notes!.isNotEmpty) ...[
                              const SizedBox(height: 8),
                              Container(
                                padding: const EdgeInsets.all(10),
                                decoration: BoxDecoration(color: c.surface, borderRadius: BorderRadius.circular(8)),
                                child: Text(d.notes!, style: TextStyle(color: c.text2)),
                              ),
                            ],
                            const SizedBox(height: 12),
                            Row(
                              children: [
                                Expanded(
                                  child: OutlinedButton(
                                    onPressed: _saving
                                        ? null
                                        : () => setState(() {
                                              _selected
                                                ..clear()
                                                ..addAll(d.selectedOptions);
                                              _notesController.text = d.notes ?? '';
                                              _editing = true;
                                            }),
                                    child: const Text('Editar decisão'),
                                  ),
                                ),
                                const SizedBox(width: 8),
                                Expanded(
                                  child: OutlinedButton(
                                    onPressed: _saving ? null : _reopen,
                                    child: const Text('Reabrir'),
                                  ),
                                ),
                              ],
                            ),
                          ],
                        ),
                      ),
                    ],
                    if (d.state == 'CANCELLED') ...[
                      const SizedBox(height: 16),
                      Panel(
                        color: c.recessed,
                        child: Text('Esta decisão foi cancelada pelo agente.', style: TextStyle(color: c.muted)),
                      ),
                    ],
                    if (showForm) ...[
                      const SizedBox(height: 16),
                      if (d.kind == 'ALTERNATIVES') ...[
                        SectionTitle(
                          d.allowMultiple ? 'Alternativas (múltipla escolha)' : 'Alternativas (escolha única ou anotações)',
                        ),
                        for (final opt in d.options) ...[
                          InkWell(
                            borderRadius: BorderRadius.circular(12),
                            onTap: _saving ? null : () => _toggleOption(opt, d.allowMultiple),
                            child: Panel(
                              color: _selected.contains(opt.id) ? c.accentTint : c.surface,
                              border: _selected.contains(opt.id) ? c.accent : c.line,
                              child: Row(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: [
                                  Icon(
                                    d.allowMultiple
                                        ? (_selected.contains(opt.id) ? Icons.check_box : Icons.check_box_outline_blank)
                                        : (_selected.contains(opt.id) ? Icons.radio_button_checked : Icons.radio_button_off),
                                    color: _selected.contains(opt.id) ? c.accent : c.muted,
                                    size: 20,
                                  ),
                                  const SizedBox(width: 10),
                                  Expanded(
                                    child: Column(
                                      crossAxisAlignment: CrossAxisAlignment.start,
                                      children: [
                                        Row(
                                          children: [
                                            Expanded(
                                              child: Text(opt.label, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 15)),
                                            ),
                                            if (opt.recommended)
                                              KindBadge(text: 'Recomendada', color: c.accent, background: c.accentTint),
                                          ],
                                        ),
                                        if (opt.description != null && opt.description!.isNotEmpty) ...[
                                          const SizedBox(height: 4),
                                          Text(opt.description!, style: TextStyle(fontSize: 13, color: c.muted)),
                                        ],
                                      ],
                                    ),
                                  ),
                                ],
                              ),
                            ),
                          ),
                          const SizedBox(height: 8),
                        ],
                      ],
                      const SizedBox(height: 8),
                      TextField(
                        controller: _notesController,
                        maxLines: 4,
                        minLines: 3,
                        decoration: InputDecoration(
                          labelText: 'Anotações',
                          hintText: d.kind == 'ALTERNATIVES'
                              ? 'Justificativa ou resposta alternativa livre…'
                              : 'Observações opcionais para o agente…',
                          border: const OutlineInputBorder(),
                        ),
                      ),
                      const SizedBox(height: 14),
                      if (d.kind == 'APPROVAL')
                        Row(
                          children: [
                            Expanded(
                              child: OutlinedButton(
                                onPressed: _saving ? null : () => _resolve(approved: false),
                                child: const Text('Rejeitar'),
                              ),
                            ),
                            const SizedBox(width: 10),
                            Expanded(
                              child: FilledButton(
                                onPressed: _saving ? null : () => _resolve(approved: true),
                                child: const Text('Aprovar'),
                              ),
                            ),
                          ],
                        )
                      else
                        ListenableBuilder(
                          listenable: _notesController,
                          builder: (_, _) {
                            final canSubmit = _selected.isNotEmpty || _notesController.text.trim().isNotEmpty;
                            return FilledButton(
                              onPressed: (_saving || !canSubmit) ? null : () => _resolve(),
                              child: const Text('Registrar decisão'),
                            );
                          },
                        ),
                      if (_editing) ...[
                        const SizedBox(height: 8),
                        TextButton(
                          onPressed: _saving ? null : () => setState(() => _editing = false),
                          child: const Text('Cancelar edição'),
                        ),
                      ],
                    ],
                  ],
                ),
    );
  }
}
