import 'package:flutter/material.dart';

const _weekdays = ['segunda', 'terça', 'quarta', 'quinta', 'sexta', 'sábado', 'domingo'];

const _months = ['janeiro', 'fevereiro', 'março', 'abril', 'maio', 'junho', 'julho', 'agosto', 'setembro', 'outubro', 'novembro', 'dezembro'];

String isoDay(DateTime d) => '${d.year}-${d.month.toString().padLeft(2, '0')}-${d.day.toString().padLeft(2, '0')}';

DateTime? parseDue(String due) {
  final today = DateUtils.dateOnly(DateTime.now());
  return switch (due) {
    '' => null,
    'hoje' => today,
    'amanhã' => today.add(const Duration(days: 1)),
    '+1w' => today.add(const Duration(days: 7)),
    _ => DateTime.tryParse(due),
  };
}

String dueText(DateTime d) => '${_weekdays[d.weekday - 1]}, ${d.day} de ${_months[d.month - 1]}';

const weekdayShortNames = ['Seg', 'Ter', 'Qua', 'Qui', 'Sex', 'Sáb', 'Dom'];

String twoDigits(int n) => n.toString().padLeft(2, '0');

String ddmm(DateTime d) => '${twoDigits(d.day)}/${twoDigits(d.month)}';
