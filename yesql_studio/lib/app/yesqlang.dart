import 'package:flutter/material.dart';
import 'package:highlight/highlight.dart';
import 'package:highlight/src/common_modes.dart';

import 'colors.dart';

final yesql = Mode(
  refs: {},
  aliases: ["yesql"],
  keywords: {
    "keyword": "if but otherwise while let break go",
    "datatype": "yes no integer string list map float datetime logical procedure none",
    "function":
        "create_database use_database delete_database create_table delete_table get_databases get_tables dump insert select filter reduce sort join left_join message write_transaction read_transaction commit collect random random_name",
    "modifier": "key autoincrement default reference maximum minimum ascending descending sum average count yank match",
  },
  illegal: "</",
  contains: [
    C_LINE_COMMENT_MODE,
    C_BLOCK_COMMENT_MODE,
    Mode(
      className: "string",
      variants: [
        QUOTE_STRING_MODE,
        APOS_STRING_MODE,
        Mode(begin: "\"", end: "\""),
      ],
    ),
    Mode(
      className: "number",
      variants: [
        Mode(
          begin:
              "(-?)(\\b0[xX][a-fA-F0-9]+|(\\b\\d+(\\.\\d*)?|\\.\\d+)([eE][-+]?\\d+)?)[i]",
          relevance: 1,
        ),
        C_NUMBER_MODE,
      ],
    ),
    Mode(
      className: "operator",
      begin: r"!=>|<>\+\+|/!\\|->:|>=|==|=|&&|\|\||<<|>>|<=|<|>|\+|\-|\*|/|%|&|\||\^|!|~|,|\[|\]",
      relevance: 0,
    ),
  ],
);

var yesqlCodeTheme = {
  'root':
  TextStyle(backgroundColor: Colors.white, color: AppColors.code),
  'keyword': TextStyle(color: AppColors.orange, fontWeight: FontWeight.bold),
  'function': TextStyle(color: AppColors.greenCode, fontWeight: FontWeight.bold),

  'datatype': TextStyle(color: AppColors.darkGreenCode, fontWeight: FontWeight.bold),
  'string': TextStyle(color: AppColors.brown),
  'number': TextStyle(color: AppColors.greenCode),
  'modifier': TextStyle(color: AppColors.greenCode, fontWeight: FontWeight.w600),
  'operator': TextStyle(color: AppColors.redCode, fontWeight: FontWeight.bold),

};