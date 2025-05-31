// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'data.dart';

// **************************************************************************
// JsonSerializableGenerator
// **************************************************************************

Data _$DataFromJson(Map<String, dynamic> json) => Data(
  datatype: $enumDecode(_$DataTypeEnumMap, json['datatype']),
  data: json['data'] as Object,
);

Map<String, dynamic> _$DataToJson(Data instance) => <String, dynamic>{
  'datatype': _$DataTypeEnumMap[instance.datatype]!,
  'data': instance.data,
};

const _$DataTypeEnumMap = {
  DataType.integer: 'integer',
  DataType.string: 'string',
  DataType.logical: 'logical',
  DataType.float: 'float',
  DataType.dateTime: 'dateTime',
  DataType.list: 'list',
  DataType.map: 'map',
  DataType.procedure: 'procedure',
  DataType.signature: 'signature',
  DataType.none: 'none',
};
